//! Emulator thread. `Mcu` is `!Send`, so it is built and lives inside the thread; the UI talks
//! to it through [`EmulatorHandle`] (commands in, latest-wins [`Snapshot`] out).
use crate::state::MAX_SPEED;
use crate::trace::{TracePull, TraceStore, Tracer, TRACE_CAP};
use pinboard_core::board::Board;
use pinboard_core::circuit::component::Component;
use pinboard_core::circuit::component_loader::ComponentLibrary;
use pinboard_core::circuit::{Circuit, CircuitSpec, Node};
use pinboard_core::mcu::assemble::{mcu_for_board, McuHandles, McuOptions};
use pinboard_core::mcu::regmap_atmega2560 as m2560;
use pinboard_core::mcu::Mcu;
use std::collections::HashMap;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::PathBuf;
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

pub const CLOCK_HZ: f64 = 16e6;
/// Wall-clock budget of one pacing slice; commands are handled between slices.
const SLICE: Duration = Duration::from_millis(2);
/// Cycles per `run_cycles` call, so one call never holds the thread for long.
const CHUNK: u64 = 20_000;
/// CPU cycles (about 10 ms at 16 MHz) over which PWM duty is measured before publishing.
const DUTY_WINDOW: u64 = 160_000;
/// Output changes in a duty window for a pin to count as PWM (2 full periods).
const PWM_MIN_EDGES: u32 = 4;
/// Largest wall-clock gap credited to the emulator in one pass (no catch-up burst).
const MAX_DT: Duration = Duration::from_millis(10);
/// Backlog kept after a slice, in seconds of emulated time at the current speed.
const MAX_BACKLOG_S: f64 = 0.01;
/// Cycles per `run_cycles` call while a circuit is active (125 us of emulated time), so a
/// pin change is solved within 125 us of when it happened and LED averaging is fine-grained.
/// The solver only sees pins at chunk boundaries, so a pulse shorter than 125 us can alias at a
/// chunk edge: it may be missed or averaged into the wrong state.
const CIRCUIT_CHUNK: u64 = 2_000;

/// USART register addresses by index: (UCSRnA, UCSRnB, UBRRnL, UBRRnH). The same on the
/// ATmega328P (index 0 only) and the ATmega2560.
const USART_REGS: [(u16, u16, u16, u16); 4] = [
    (m2560::UCSR0A, m2560::UCSR0B, m2560::UBRR0L, m2560::UBRR0H),
    (m2560::UCSR1A, m2560::UCSR1B, m2560::UBRR1L, m2560::UBRR1H),
    (m2560::UCSR2A, m2560::UCSR2B, m2560::UBRR2L, m2560::UBRR2H),
    (m2560::UCSR3A, m2560::UCSR3B, m2560::UBRR3L, m2560::UBRR3H),
];
/// UCSRnA U2X bit and UCSRnB RXEN/TXEN bits (ATmega datasheet, USART section).
const U2X_BIT: u8 = 1 << 1;
const TXEN_BIT: u8 = 1 << 3;
const RXEN_BIT: u8 = 1 << 4;

/// Baud rate implied by UBRR and U2X at `clock_hz` (rounded to the nearest whole baud).
pub fn baud_from_regs(u2x: bool, ubrr: u16, clock_hz: f64) -> u32 {
    let div = if u2x { 8.0 } else { 16.0 } * (f64::from(ubrr) + 1.0);
    (clock_hz / div).round() as u32
}

/// Baud rates in the Arduino IDE's Serial Monitor dropdown.
pub const BAUD_RATES: [u32; 13] = [
    300, 1200, 2400, 4800, 9600, 19200, 38400, 57600, 74880, 115200, 230400, 250000, 2_000_000,
];

/// The sketch's baud is derived from UBRR (9600 reads as 9615), so allow 4 percent.
pub fn baud_matches(sketch: u32, picked: u32) -> bool {
    picked != 0 && (f64::from(sketch) - f64::from(picked)).abs() / f64::from(picked) <= 0.04
}

/// The dropdown rate closest to the sketch's derived baud.
pub fn nearest_baud(sketch: u32) -> u32 {
    BAUD_RATES
        .into_iter()
        .min_by_key(|b| b.abs_diff(sketch))
        .unwrap_or(9600)
}

#[derive(Debug)]
#[allow(dead_code)] // API for later panels (stimulus, serial input)
pub enum Command {
    /// Build the board and load the hex text (paused, from reset).
    Load {
        board_toml: PathBuf,
        hex: String,
    },
    Run,
    Stop,
    Reset,
    /// Real-time multiplier; `>= MAX_SPEED` means as fast as possible.
    SetSpeed(f32),
    /// Circuit (breadboard, wires, components) to simulate with the board. Built inside the
    /// thread; may arrive before `Load` and is re-applied on every `Load` and `Reset`. A spec
    /// that fails to build sets `Snapshot::circuit_error` and keeps the previous circuit.
    /// `extra` are per-instance library variants (`resistor@330ohm`, `led@blue`) the spec
    /// names; they are inserted into the thread's library clone before building.
    SetCircuit {
        spec: Box<CircuitSpec>,
        extra: Vec<Component>,
    },
    /// Set a named input of a part instance (`pressed` of a pushbutton, `position` of a
    /// potentiometer, ...). The value is coerced into the input's range; unknown ids and
    /// inputs are ignored. Remembered across circuit rebuilds and resets.
    SetInput {
        component_id: String,
        input: String,
        value: f64,
    },
    /// Nodes whose voltage the snapshot reports in `probe_voltages`, each under a caller key
    /// (the multimeter's probes). Replaces the previous list; an empty list switches probing
    /// off, so there is no per-solve cost without probes. Survives circuit rebuilds and resets.
    SetProbes(Vec<(String, Node)>),
    /// Oscilloscope: record the voltage of these nodes over simulation time (see
    /// [`crate::trace`]); pull with [`EmulatorHandle::trace_pull`]. Replaces the list (a probe
    /// whose key and node are unchanged keeps its history); an empty list switches tracing off
    /// and frees the buffers, so an idle scope costs nothing.
    SetTrace(Vec<(String, Node)>),
    /// External digital stimulus on an Arduino pin (`None` releases it).
    SetPin {
        pin: u8,
        level: Option<bool>,
    },
    SetAnalog {
        pin: u8,
        volts: f32,
    },
    /// Replace the program with a flash `image` (as written by a bootloader upload) and run it.
    Program {
        board_toml: PathBuf,
        image: Vec<u8>,
    },
    /// Bytes for the receiver of USART `index` (ignored when no board is loaded).
    SerialRx {
        index: usize,
        bytes: Vec<u8>,
    },
    #[cfg(test)]
    Panic,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct PinState {
    /// `Some(level)` when the MCU drives the pin, `None` when it is an input.
    pub driven: Option<bool>,
    /// Resulting pin level.
    pub level: bool,
}

/// A byte the transmitter finished: USART index, byte, and the CPU cycle its stop bit ended on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TxByte {
    pub usart: usize,
    pub byte: u8,
    pub cycle: u64,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct LedState {
    pub id: String,
    /// 0..=1, time-weighted average over the last slice.
    pub brightness: f32,
    /// Current in mA at the end of the slice.
    pub current_ma: f32,
}

#[derive(Debug, Clone, Default)]
pub struct Snapshot {
    pub loaded: bool,
    pub running: bool,
    pub cycles: u64,
    pub sim_seconds: f64,
    pub pins: Vec<PinState>,
    /// Level changes per pin since load/reset.
    pub toggles: Vec<u64>,
    /// Duty cycle (0..=1) per pin of a pin the MCU drives with a repeating waveform (PWM),
    /// measured from output edges over windows of about 10 ms; `None` for static levels.
    pub pwm_duty: Vec<Option<f32>>,
    /// LEDs of the circuit, sorted by id; brightness is averaged over the last slice.
    pub leds: Vec<LedState>,
    /// Instantaneous output values per part instance (`brightness`, ...), by instance id.
    pub part_outputs: std::collections::BTreeMap<String, std::collections::BTreeMap<String, f64>>,
    /// Voltage per requested probe key (`Command::SetProbes`); `None` = open (floating net, a
    /// node outside the solved circuit, or no circuit yet). Empty when no probes are set.
    pub probe_voltages: std::collections::BTreeMap<String, Option<f64>>,
    /// Pins over the overcurrent limit (empty without a circuit).
    pub circuit_warnings: Vec<String>,
    /// Nets with a component pin but no path to a source.
    pub floating: usize,
    /// Why the last `SetCircuit` (or a solve) failed.
    pub circuit_error: Option<String>,
    /// Serial TX bytes; handed out once by [`EmulatorHandle::snapshot`].
    pub serial_tx: Vec<TxByte>,
    /// USARTs the loaded board has (0 before a successful load).
    pub usart_count: usize,
    /// Baud rate per USART from its UBRR/U2X registers; `None` while RX and TX are both off.
    pub usart_baud: Vec<Option<u32>>,
    pub error: Option<String>,
    /// Measured emulation speed in Mcycles per wall second.
    pub mcycles_per_s: f64,
}

pub struct EmulatorHandle {
    tx: Option<Sender<Command>>,
    shared: Arc<Mutex<Snapshot>>,
    trace: Arc<Mutex<TraceStore>>,
    thread: Option<JoinHandle<()>>,
}

impl EmulatorHandle {
    pub fn spawn() -> Self {
        let (tx, rx) = channel();
        let shared = Arc::new(Mutex::new(Snapshot::default()));
        let s2 = shared.clone();
        let trace = Arc::new(Mutex::new(TraceStore::new(CLOCK_HZ, TRACE_CAP)));
        let t2 = trace.clone();
        let thread = std::thread::Builder::new()
            .name("emulator".into())
            .spawn(move || Worker::with_trace(s2, t2).run(rx))
            .expect("spawn emulator thread");
        EmulatorHandle {
            tx: Some(tx),
            shared,
            trace,
            thread: Some(thread),
        }
    }

    pub fn send(&self, c: Command) {
        if let Some(tx) = &self.tx {
            let _ = tx.send(c);
        }
    }

    /// A clone of the command channel, for threads that feed the emulator directly.
    pub fn sender(&self) -> Option<Sender<Command>> {
        self.tx.clone()
    }

    /// A cheap probe of the current run state that outlives borrows of the handle.
    pub fn running_probe(&self) -> impl Fn() -> bool + Send + 'static {
        let shared = self.shared.clone();
        move || shared.lock().unwrap_or_else(|e| e.into_inner()).running
    }

    /// The last `window_s` seconds of simulation time of the traced nodes (`Command::SetTrace`),
    /// at most `2 * cols + 2` points each; see [`TraceStore::pull`]. Never blocks on emulation.
    pub fn trace_pull(&self, window_s: f64, cols: usize, known: Option<(u64, f64)>) -> TracePull {
        self.trace
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .pull(window_s, cols, known)
    }

    /// Latest snapshot. Never blocks on emulation. Serial bytes are handed out exactly once.
    pub fn snapshot(&self) -> Snapshot {
        let mut g = self.shared.lock().unwrap_or_else(|e| e.into_inner());
        let out = g.clone();
        g.serial_tx.clear();
        out
    }
}

impl Drop for EmulatorHandle {
    fn drop(&mut self) {
        self.tx = None; // disconnects the channel, the thread exits
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

struct Session {
    mcu: Mcu,
    handles: McuHandles,
    board: Board,
    /// The component library, or the message explaining why it could not be loaded.
    lib: Result<ComponentLibrary, String>,
}

/// A built circuit plus the cycle-weighted LED brightness accumulated since the last publish.
struct Live {
    circuit: Circuit,
    acc: HashMap<String, f64>,
    /// Cycle-weighted sums of every part output (per-segment brightness of displays, ...).
    out_acc: HashMap<String, HashMap<String, f64>>,
    acc_cycles: u64,
}

impl Live {
    /// Re-solve if pins changed and credit the current LED state with `cycles` cycles.
    fn after_chunk(&mut self, mcu: &Mcu, cycles: u64) -> Option<String> {
        let err = self
            .circuit
            .update_mcu(mcu)
            .err()
            .map(|e| format!("circuit: {e}"));
        if let Some(st) = self.circuit.state() {
            for (id, b) in &st.led_brightness {
                // Look up first: cloning the id for `entry` allocated on every chunk.
                match self.acc.get_mut(id) {
                    Some(a) => *a += b * cycles as f64,
                    None => {
                        self.acc.insert(id.clone(), b * cycles as f64);
                    }
                }
            }
        }
        if let Some(st) = self.circuit.state() {
            for (id, outs) in &st.part_outputs {
                if !self.out_acc.contains_key(id) {
                    self.out_acc.insert(id.clone(), HashMap::new());
                }
                let m = self.out_acc.get_mut(id).expect("just inserted");
                for (name, v) in outs {
                    match m.get_mut(name) {
                        Some(a) => *a += v * cycles as f64,
                        None => {
                            m.insert(name.clone(), v * cycles as f64);
                        }
                    }
                }
            }
        }
        self.acc_cycles += cycles;
        err
    }
}

struct Worker {
    shared: Arc<Mutex<Snapshot>>,
    session: Option<Session>,
    spec: Option<CircuitSpec>,
    extra: Vec<Component>,
    live: Option<Live>,
    /// Last value set per (instance id, input name); re-applied when the circuit is rebuilt.
    inputs: HashMap<(String, String), f64>,
    /// Probed nodes by caller key; read from the solved state in `refresh`.
    probes: Vec<(String, Node)>,
    /// Oscilloscope acquisition (`None` = off: no cost) and the store the handle pulls from.
    tracer: Option<Tracer>,
    trace: Arc<Mutex<TraceStore>>,
    /// Duty measurement: (cycles in window, per pin (high cycles, edges)) not yet published.
    duty_acc: (u64, Vec<(u64, u32)>),
    snap: Snapshot,
    speed: f32,
    owed: f64,
    last: Instant,
    rate_t: Instant,
    rate_c: u64,
}

impl Worker {
    #[cfg(test)]
    fn new(shared: Arc<Mutex<Snapshot>>) -> Self {
        Self::with_trace(
            shared,
            Arc::new(Mutex::new(TraceStore::new(CLOCK_HZ, TRACE_CAP))),
        )
    }

    fn with_trace(shared: Arc<Mutex<Snapshot>>, trace: Arc<Mutex<TraceStore>>) -> Self {
        Worker {
            shared,
            session: None,
            spec: None,
            extra: Vec::new(),
            live: None,
            inputs: HashMap::new(),
            probes: Vec::new(),
            tracer: None,
            trace,
            duty_acc: (0, Vec::new()),
            snap: Snapshot::default(),
            speed: 1.0,
            owed: 0.0,
            last: Instant::now(),
            rate_t: Instant::now(),
            rate_c: 0,
        }
    }

    fn run(mut self, rx: std::sync::mpsc::Receiver<Command>) {
        loop {
            // Idle: block (with a timeout) instead of spinning.
            let wait = if self.snap.running {
                Duration::ZERO
            } else {
                Duration::from_millis(200)
            };
            match rx.recv_timeout(wait) {
                Ok(c) => {
                    self.handle(c);
                    while let Ok(c) = rx.try_recv() {
                        self.handle(c);
                    }
                }
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return,
            }
            if self.snap.running {
                self.slice();
                // Still behind (or at max speed): keep running. Sleeping here would idle the
                // thread for a third of every 2 ms slice.
                if self.speed < MAX_SPEED && self.owed < 1.0 {
                    std::thread::sleep(Duration::from_millis(1));
                }
            }
        }
    }

    fn publish(&mut self) {
        let mut g = self.shared.lock().unwrap_or_else(|e| e.into_inner());
        let mut pending = std::mem::take(&mut g.serial_tx);
        pending.append(&mut self.snap.serial_tx);
        *g = self.snap.clone();
        g.serial_tx = pending;
        self.snap.serial_tx.clear();
    }

    fn fail(&mut self, msg: String) {
        self.snap.running = false;
        self.snap.error = Some(msg);
    }

    fn on_panic(&mut self, p: Box<dyn std::any::Any + Send>) {
        self.session = None;
        self.live = None;
        self.snap.loaded = false;
        self.fail(format!("emulator panic: {}", panic_text(&*p)));
    }

    fn handle(&mut self, c: Command) {
        if let Err(p) = catch_unwind(AssertUnwindSafe(|| self.handle_inner(c))) {
            self.on_panic(p);
        }
        self.publish();
    }

    fn handle_inner(&mut self, c: Command) {
        match c {
            Command::Load { board_toml, hex } => {
                self.snap = Snapshot::default();
                self.session = None;
                self.live = None;
                // Old-session serial bytes must not leak into the new session.
                self.shared
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .serial_tx
                    .clear();
                if hex.trim().is_empty() {
                    self.fail("hex file is empty".into());
                    return;
                }
                let built = Board::load(&board_toml)
                    .map_err(|e| {
                        if board_toml.exists() {
                            format!("board: {e}")
                        } else {
                            let data = board_toml.ancestors().nth(3).unwrap_or(&board_toml);
                            // boards/<name>/board.toml: the data root is three levels up.
                            format!(
                                "board: {e} (missing {}; data dir {})",
                                board_toml.display(),
                                data.display()
                            )
                        }
                    })
                    .and_then(|b| {
                        mcu_for_board(&b, McuOptions::default())
                            .map(|(m, h)| (m, h, b))
                            .map_err(|e| e.to_string())
                    })
                    .and_then(|(mut mcu, handles, b)| {
                        mcu.load_hex(&hex).map_err(|e| e.to_string())?;
                        // boards/<name>/board.toml: components live in <data root>/components.
                        let lib = match board_toml.ancestors().nth(3) {
                            Some(r) => {
                                let dir = r.join("components");
                                ComponentLibrary::scan(&dir).map_err(|es| {
                                    let msgs: Vec<String> =
                                        es.iter().map(|e| e.to_string()).collect();
                                    format!(
                                        "circuit: cannot load components from {}: {}",
                                        dir.display(),
                                        msgs.join("; ")
                                    )
                                })
                            }
                            None => Err(format!(
                                "circuit: cannot load components: no data root above {}",
                                board_toml.display()
                            )),
                        };
                        Ok(Session {
                            mcu,
                            handles,
                            board: b,
                            lib,
                        })
                    });
                match built {
                    Ok(s) => {
                        self.session = Some(s);
                        self.snap.loaded = true;
                        self.rebuild_circuit();
                        self.refresh();
                        self.trace_restart();
                    }
                    Err(e) => {
                        self.fail(e);
                        self.trace_restart();
                    }
                }
            }
            Command::Run => {
                if self.session.is_some() {
                    self.snap.running = true;
                    self.snap.error = None;
                    self.owed = 0.0;
                    self.last = Instant::now();
                    self.rate_t = self.last;
                    self.rate_c = self.snap.cycles;
                }
            }
            Command::Stop => {
                self.snap.running = false;
                self.snap.mcycles_per_s = 0.0;
            }
            Command::Reset => {
                if let Some(s) = &mut self.session {
                    s.mcu.reset();
                    let n = self.snap.toggles.len();
                    self.snap.toggles = vec![0; n];
                    self.snap.pwm_duty = vec![None; n];
                    self.duty_acc = (0, Vec::new());
                    self.snap.error = None;
                    self.owed = 0.0;
                    self.rate_c = 0;
                    self.rebuild_circuit();
                    self.refresh();
                    self.trace_restart();
                }
            }
            Command::SetSpeed(v) => self.speed = v.max(0.0),
            Command::SetCircuit { spec, extra } => {
                // A spec that fails to build must not replace the last good one (Load re-applies it).
                let prev = self.spec.replace(*spec);
                let prev_extra = std::mem::replace(&mut self.extra, extra);
                if !self.rebuild_circuit() {
                    self.spec = prev;
                    self.extra = prev_extra;
                }
                self.refresh();
                self.trace_sample_now();
            }
            Command::SetInput {
                component_id,
                input,
                value,
            } => {
                if let Some(l) = &mut self.live {
                    // Date the change at the present bus cycle: a timed part (encoder, bouncing
                    // button) schedules its edges from this instant, not from the last chunk.
                    if let Some(s) = &self.session {
                        l.circuit.sync_clock(s.mcu.with_pins(|p| p.now()));
                    }
                    let _ = l.circuit.set_input(&component_id, &input, value);
                }
                self.inputs.insert((component_id, input), value);
                if let (Some(l), Some(s)) = (&mut self.live, &self.session) {
                    if let Some(e) = l.after_chunk(&s.mcu, 0) {
                        self.snap.circuit_error = Some(e);
                    }
                }
                self.refresh();
                self.trace_sample_now();
            }
            Command::SetProbes(probes) => {
                self.probes = probes;
                self.refresh();
            }
            Command::SetTrace(nodes) => self.set_trace(nodes),
            Command::SetPin { pin, level } => {
                if let Some(s) = &self.session {
                    s.mcu.with_pins(|p| p.set_external(pin, level));
                }
            }
            Command::SetAnalog { pin, volts } => {
                if let Some(s) = &self.session {
                    s.mcu.with_pins(|p| p.set_external_analog(pin, volts));
                }
            }
            Command::Program { board_toml, image } => {
                let hex = crate::bootloader::image_to_hex(&image);
                self.handle_inner(Command::Load { board_toml, hex });
                self.handle_inner(Command::Run);
            }
            Command::SerialRx { index, bytes } => {
                if let Some(h) = self
                    .session
                    .as_ref()
                    .and_then(|s| s.handles.usarts.get(index))
                {
                    h.push_rx(&bytes);
                }
            }
            #[cfg(test)]
            Command::Panic => panic!("forced test panic"),
        }
    }

    /// Run one pacing slice and publish.
    fn slice(&mut self) {
        match catch_unwind(AssertUnwindSafe(|| self.slice_inner())) {
            Ok(Ok(())) => {}
            Ok(Err(e)) => self.fail(format!("cpu error: {e}")),
            Err(p) => self.on_panic(p),
        }
        self.publish();
    }

    fn slice_inner(&mut self) -> Result<(), String> {
        let now = Instant::now();
        let dt = now.duration_since(self.last).min(MAX_DT);
        self.last = now;
        let Some(s) = self.session.as_mut() else {
            return Ok(());
        };
        let chunk = if self.live.is_some() {
            CIRCUIT_CHUNK
        } else {
            CHUNK
        };
        let live = &mut self.live;
        let tracer = &mut self.tracer;
        let store = &self.trace;
        if let Some(t) = tracer.as_mut().filter(|t| !t.attached()) {
            t.rebase(&s.mcu);
        }
        let mut circuit_err = None;
        let mut run = |mcu: &mut Mcu, n: u64| -> Result<u64, String> {
            let start = mcu.cpu.cycles;
            // K5: with an active timed part the circuit runs the MCU itself (exact edge replay
            // and event stops); otherwise this is the plain path, unchanged.
            let mut kept = None;
            match live.as_mut().filter(|l| l.circuit.timed_active()) {
                Some(l) => {
                    l.circuit.set_keep_edges(tracer.is_some());
                    match l.circuit.run_timed(mcu, n) {
                        Ok(()) => {}
                        Err(pinboard_core::circuit::RunError::Cpu(e)) => return Err(e.to_string()),
                        Err(e) => circuit_err = Some(format!("circuit: {e}")),
                    }
                    kept = tracer.is_some().then(|| l.circuit.take_kept_edges());
                }
                None => mcu.run_cycles(n).map_err(|e| e.to_string())?,
            }
            let done = mcu.cpu.cycles - start;
            if let Some(l) = live.as_mut() {
                if let Some(e) = l.after_chunk(mcu, done) {
                    circuit_err = Some(e);
                }
            }
            if let Some(t) = tracer.as_mut() {
                t.chunk(store, mcu, live.as_ref().map(|l| &l.circuit), kept);
            }
            Ok(done)
        };
        let res = if self.speed >= MAX_SPEED {
            let t = Instant::now();
            let mut r = Ok(());
            while t.elapsed() < SLICE {
                if let Err(e) = run(&mut s.mcu, chunk) {
                    r = Err(e);
                    break;
                }
            }
            r
        } else {
            self.owed += dt.as_secs_f64() * CLOCK_HZ * self.speed as f64;
            // Run the owed cycles in chunks and stop at the slice budget, so Stop and
            // other commands are never delayed by a long single call.
            let t = Instant::now();
            let mut r = Ok(());
            while self.owed >= 1.0 && t.elapsed() < SLICE {
                let n = (self.owed as u64).min(chunk);
                match run(&mut s.mcu, n) {
                    Ok(done) => self.owed -= done as f64,
                    Err(e) => {
                        r = Err(e);
                        break;
                    }
                }
            }
            // Drop backlog beyond one capped pass so a slow host never catches up in a burst.
            self.owed = self.owed.min(CLOCK_HZ * MAX_BACKLOG_S * self.speed as f64);
            r
        };
        if circuit_err.is_some() {
            self.snap.circuit_error = circuit_err;
        }
        self.refresh();
        let el = self.rate_t.elapsed().as_secs_f64();
        if el >= 0.25 {
            self.snap.mcycles_per_s = (self.snap.cycles - self.rate_c) as f64 / el / 1e6;
            self.rate_t = Instant::now();
            self.rate_c = self.snap.cycles;
        }
        res
    }

    /// (Re)build the circuit from the stored spec. Returns false if the spec failed to build
    /// (the error goes to `Snapshot::circuit_error` and the previous circuit is kept);
    /// true otherwise, including when there is no session yet (the spec waits for `Load`).
    fn rebuild_circuit(&mut self) -> bool {
        let (Some(s), Some(spec)) = (&self.session, &self.spec) else {
            return true;
        };
        let lib = match &s.lib {
            Ok(lib) => lib,
            Err(e) => {
                self.snap.circuit_error = Some(e.clone());
                return false;
            }
        };
        let mut with_extra;
        let lib = if self.extra.is_empty() {
            lib
        } else {
            with_extra = lib.clone();
            for c in &self.extra {
                with_extra.insert(c.clone());
            }
            &with_extra
        };
        match Circuit::build(&s.board, lib, spec) {
            Ok(mut c) => {
                // The old circuit hands the pin bus back (edge log off unless the scope needs it).
                if let Some(mut old) = self.live.take() {
                    old.circuit.release(&s.mcu, self.tracer.is_some());
                }
                c.set_clock(s.mcu.with_pins(|p| p.now()));
                for ((id, input), v) in &self.inputs {
                    let _ = c.set_input(id, input, *v);
                }
                let mut l = Live {
                    circuit: c,
                    acc: HashMap::new(),
                    out_acc: HashMap::new(),
                    acc_cycles: 0,
                };
                self.snap.circuit_error = l.after_chunk(&s.mcu, 0);
                self.live = Some(l);
                true
            }
            Err(e) => {
                self.snap.circuit_error = Some(format!("circuit: {e}"));
                false
            }
        }
    }

    /// Fold a duty window into the running one and publish once it spans `DUTY_WINDOW` cycles.
    /// A pin counts as PWM when it changed at least `PWM_MIN_EDGES` times in that span.
    fn accumulate_duty(
        acc: &mut (u64, Vec<(u64, u32)>),
        out: &mut Vec<Option<f32>>,
        (total, pins): (u64, Vec<(u64, u32)>),
    ) {
        if acc.1.len() != pins.len() || out.len() != pins.len() {
            *acc = (0, vec![(0, 0); pins.len()]);
            *out = vec![None; pins.len()];
        }
        acc.0 += total;
        for (a, p) in acc.1.iter_mut().zip(&pins) {
            a.0 += p.0;
            a.1 += p.1;
        }
        if acc.0 >= DUTY_WINDOW {
            for (i, a) in acc.1.iter().enumerate() {
                out[i] = (a.1 >= PWM_MIN_EDGES)
                    .then(|| (a.0 as f64 / acc.0 as f64).clamp(0.0, 1.0) as f32);
            }
            *acc = (0, vec![(0, 0); acc.1.len()]);
        }
    }

    /// Switch tracing on for `nodes` (or off when empty).
    fn set_trace(&mut self, nodes: Vec<(String, Node)>) {
        let keep: Vec<bool> = nodes
            .iter()
            .map(|n| self.tracer.as_ref().is_some_and(|t| t.nodes().contains(n)))
            .collect();
        if let (Some(t), Some(s)) = (&self.tracer, &self.session) {
            t.detach(&s.mcu);
        }
        self.store()
            .set_keys(nodes.iter().map(|n| n.0.clone()).collect(), &keep);
        if nodes.is_empty() {
            self.tracer = None;
            return;
        }
        let mut t = Tracer::new(nodes);
        if let Some(s) = &self.session {
            t.rebase(&s.mcu);
            t.snapshot_now(&self.trace, &s.mcu, self.live.as_ref().map(|l| &l.circuit));
        }
        self.tracer = Some(t);
    }

    fn store(&self) -> std::sync::MutexGuard<'_, TraceStore> {
        self.trace.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Time restarted (load / reset): new trace epoch, record the starting state.
    fn trace_restart(&mut self) {
        self.store().clear();
        self.trace_attach();
    }

    /// Re-attach the tracer to the (new) session and record the present state.
    fn trace_attach(&mut self) {
        if let (Some(t), Some(s)) = (&mut self.tracer, &self.session) {
            t.rebase(&s.mcu);
            t.snapshot_now(&self.trace, &s.mcu, self.live.as_ref().map(|l| &l.circuit));
        }
    }

    /// Record the present state when the circuit changed without time passing (input, rebuild).
    fn trace_sample_now(&mut self) {
        if let (Some(t), Some(s)) = (&self.tracer, &self.session) {
            if t.attached() {
                t.snapshot_now(&self.trace, &s.mcu, self.live.as_ref().map(|l| &l.circuit));
            }
        }
    }

    /// Fill `probe_voltages` from the last solved state (one net lookup per probe).
    fn refresh_probes(&mut self) {
        let volts = |w: &Self, n: &Node| {
            let l = w.live.as_ref()?;
            l.circuit
                .voltage(l.circuit.state()?, n)
                .filter(|v| v.is_finite())
        };
        let m = self
            .probes
            .iter()
            .map(|(k, n)| (k.clone(), volts(self, n)))
            .collect();
        self.snap.probe_voltages = m;
    }

    /// Copy emulator state into the snapshot.
    fn refresh(&mut self) {
        self.refresh_probes();
        let Some(s) = self.session.as_mut() else {
            return;
        };
        self.snap.cycles = s.mcu.cpu.cycles;
        self.snap.sim_seconds = s.mcu.cpu.cycles as f64 / CLOCK_HZ;
        let (pins, events, duty) = s.mcu.with_pins(|p| {
            let ev = p.drain_events();
            let duty = p.take_duty();
            let v: Vec<PinState> = (0..p.len() as u8)
                .map(|i| PinState {
                    driven: p.driven_level(i),
                    level: p.read_pin(i),
                })
                .collect();
            (v, ev, duty)
        });
        Self::accumulate_duty(&mut self.duty_acc, &mut self.snap.pwm_duty, duty);
        if self.snap.toggles.len() != pins.len() {
            self.snap.toggles = vec![0; pins.len()];
        }
        for e in events {
            if let Some(t) = self.snap.toggles.get_mut(e.pin as usize) {
                *t += 1;
            }
        }
        self.snap.pins = pins;
        if let Some(l) = &mut self.live {
            if let Some(st) = l.circuit.state() {
                let mut leds: Vec<LedState> = st
                    .led_brightness
                    .iter()
                    .map(|(id, &inst)| {
                        let b = if l.acc_cycles > 0 {
                            l.acc.get(id).copied().unwrap_or(0.0) / l.acc_cycles as f64
                        } else {
                            inst
                        };
                        LedState {
                            id: id.clone(),
                            brightness: b.clamp(0.0, 1.0) as f32,
                            current_ma: st.component_ma.get(id).copied().unwrap_or(0.0) as f32,
                        }
                    })
                    .collect();
                leds.sort_by(|a, b| a.id.cmp(&b.id));
                self.snap.leds = leds;
                // Time-weighted over the slice (so multiplexed displays read as a steady duty);
                // an output with no accumulated time keeps its instantaneous value.
                self.snap.part_outputs = st
                    .part_outputs
                    .iter()
                    .map(|(k, v)| {
                        let avg = |name: &String, inst: f64| match l.out_acc.get(k) {
                            Some(m) if l.acc_cycles > 0 => {
                                m.get(name).map_or(inst, |a| a / l.acc_cycles as f64)
                            }
                            _ => inst,
                        };
                        (
                            k.clone(),
                            v.iter().map(|(n, &x)| (n.clone(), avg(n, x))).collect(),
                        )
                    })
                    .collect();
                self.snap.circuit_warnings = st.overcurrent.clone();
                self.snap.floating = st.floating_nets.len();
            }
            l.acc.clear();
            l.out_acc.clear();
            l.acc_cycles = 0;
        }
        for (i, h) in s.handles.usarts.iter().enumerate() {
            self.snap
                .serial_tx
                .extend(h.take_tx_frames().into_iter().map(|f| TxByte {
                    usart: i,
                    byte: f.data as u8,
                    cycle: f.cycle,
                }));
        }
        self.snap.usart_count = s.handles.usarts.len();
        self.snap.usart_baud = (0..s.handles.usarts.len())
            .map(|i| {
                let (a, b, lo, hi) = USART_REGS[i.min(USART_REGS.len() - 1)];
                let cpu = &mut s.mcu.cpu;
                if cpu.read_data(b) & (RXEN_BIT | TXEN_BIT) == 0 {
                    return None;
                }
                let u2x = cpu.read_data(a) & U2X_BIT != 0;
                let ubrr =
                    (u16::from(cpu.read_data(hi) & 0x0F) << 8) | u16::from(cpu.read_data(lo));
                Some(baud_from_regs(u2x, ubrr, CLOCK_HZ))
            })
            .collect();
    }
}

fn panic_text(p: &(dyn std::any::Any + Send)) -> String {
    p.downcast_ref::<&str>()
        .map(|s| s.to_string())
        .or_else(|| p.downcast_ref::<String>().cloned())
        .unwrap_or_else(|| "unknown".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use pinboard_core::circuit::{
        BreadboardPreset, BreadboardSpec, Hole, Node, PlacedComponent, Polarity, RailSide, Wire,
    };

    fn root() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..")
    }
    fn load(h: &EmulatorHandle, hex: String) {
        h.send(Command::Load {
            board_toml: root().join("boards/uno/board.toml"),
            hex,
        });
    }
    fn blink() -> String {
        std::fs::read_to_string(root().join("firmware/out/blink_uno.hex")).unwrap()
    }
    fn wait(ms: u64) {
        std::thread::sleep(Duration::from_millis(ms));
    }

    #[test]
    fn runs_in_real_time_and_stops_and_resets() {
        let h = EmulatorHandle::spawn();
        load(&h, blink());
        h.send(Command::Run);
        let t0 = Instant::now();
        wait(300);
        let s = h.snapshot();
        let wall = t0.elapsed().as_secs_f64();
        assert!(s.running && s.error.is_none(), "{:?}", s.error);
        // Never faster than real time (plus the first-slice allowance), whatever the load.
        let ideal = wall * CLOCK_HZ;
        assert!(s.cycles > 0, "no progress");
        assert!((s.cycles as f64) < ideal * 1.5 + 400_000.0, "{}", s.cycles);
        // Progress is monotonic.
        wait(50);
        assert!(h.snapshot().cycles >= s.cycles);
        // Proportionality to wall time is only meaningful when optimised; debug builds on a
        // loaded machine can be arbitrarily slow.
        if !cfg!(debug_assertions) {
            assert!((s.cycles as f64) > ideal * 0.3, "{} of {ideal}", s.cycles);
        }
        h.send(Command::Stop);
        wait(50);
        let a = h.snapshot().cycles;
        wait(100);
        assert_eq!(a, h.snapshot().cycles);
        h.send(Command::Reset);
        wait(50);
        assert_eq!(h.snapshot().cycles, 0);
    }

    #[test]
    fn max_speed_toggles_d13() {
        let h = EmulatorHandle::spawn();
        load(&h, blink());
        h.send(Command::SetSpeed(MAX_SPEED));
        h.send(Command::Run);
        wait(300);
        let s = h.snapshot();
        assert!(s.toggles[13] > 0, "no D13 events, cycles {}", s.cycles);
        assert!(s.mcycles_per_s > 0.0);
    }

    #[test]
    fn corrupt_hex_reports_error() {
        let h = EmulatorHandle::spawn();
        load(&h, "this is not hex".into());
        wait(100);
        let s = h.snapshot();
        assert!(s.error.is_some() && !s.loaded);
        h.send(Command::Run); // no session: ignored
        wait(50);
        assert!(!h.snapshot().running);
    }

    #[test]
    fn panic_is_caught_and_thread_survives() {
        let h = EmulatorHandle::spawn();
        load(&h, blink());
        h.send(Command::Panic);
        wait(100);
        let s = h.snapshot();
        assert!(s.error.unwrap().contains("panic"));
        load(&h, blink());
        wait(100);
        assert!(h.snapshot().loaded);
    }

    #[test]
    fn stop_is_prompt_at_high_speed() {
        // The circuit variant exercises the chunked path (CIRCUIT_CHUNK) at high speed.
        for (speed, with_circuit) in [(50.0_f32, false), (99.0, false), (50.0, true), (99.0, true)]
        {
            let h = EmulatorHandle::spawn();
            if with_circuit {
                h.send(Command::SetCircuit {
                    spec: Box::new(led_spec()),
                    extra: vec![],
                });
            }
            load(&h, blink());
            h.send(Command::SetSpeed(speed));
            h.send(Command::Run);
            wait(300);
            assert!(h.snapshot().running);
            let t = Instant::now();
            h.send(Command::Stop);
            while h.snapshot().running {
                assert!(
                    t.elapsed() < Duration::from_millis(500),
                    "stop not observed at {speed}x"
                );
                std::thread::sleep(Duration::from_millis(1));
            }
            let ms = t.elapsed().as_secs_f64() * 1e3;
            eprintln!("stop latency at {speed}x: {ms:.1} ms");
            let limit = if cfg!(debug_assertions) { 250.0 } else { 50.0 };
            assert!(ms < limit, "stop took {ms:.1} ms at {speed}x");
        }
    }

    #[test]
    fn empty_hex_reports_error() {
        for hex in ["", "  \n\t "] {
            let h = EmulatorHandle::spawn();
            load(&h, hex.into());
            wait(100);
            let s = h.snapshot();
            assert!(!s.loaded);
            assert_eq!(s.error.as_deref(), Some("hex file is empty"));
        }
    }

    #[test]
    fn missing_board_names_data_dir() {
        let h = EmulatorHandle::spawn();
        h.send(Command::Load {
            board_toml: PathBuf::from("/nonexistent/pinboard/boards/uno/board.toml"),
            hex: blink(),
        });
        wait(100);
        let s = h.snapshot();
        assert!(!s.loaded);
        let e = s.error.unwrap();
        assert!(
            e.starts_with("board:") && e.contains("/nonexistent/pinboard"),
            "{e}"
        );
    }

    #[test]
    fn load_clears_pending_serial_from_old_session() {
        let h = EmulatorHandle::spawn();
        let hello =
            std::fs::read_to_string(root().join("firmware/out/serial_hello_uno.hex")).unwrap();
        load(&h, hello);
        h.send(Command::SetSpeed(MAX_SPEED));
        h.send(Command::Run);
        // Do not call snapshot() here: pending serial bytes must stay in the shared state.
        wait(300);
        h.send(Command::Stop);
        wait(50);
        let pending = h.shared.lock().unwrap().serial_tx.len();
        assert!(pending > 0, "no old bytes before Load");
        load(&h, blink());
        wait(100);
        let s = h.snapshot();
        assert!(s.loaded);
        assert!(
            s.serial_tx.is_empty(),
            "old bytes leaked: {:?}",
            s.serial_tx
        );
    }

    #[test]
    fn baud_tolerance_and_nearest() {
        assert!(baud_matches(9615, 9600));
        assert!(baud_matches(117_647, 115_200));
        assert!(!baud_matches(9600, 19200));
        assert!(!baud_matches(9600, 0));
        assert_eq!(nearest_baud(9615), 9600);
        assert_eq!(nearest_baud(117_647), 115_200);
    }

    #[test]
    fn every_standard_baud_matches_via_real_ubrr() {
        for b in BAUD_RATES {
            let ok = |u2x: bool| {
                let mul = if u2x { 8.0 } else { 16.0 };
                let ubrr = (CLOCK_HZ / (mul * f64::from(b)) - 1.0).round().max(0.0) as u16;
                let got = baud_from_regs(u2x, ubrr, CLOCK_HZ);
                let m = baud_matches(got, b);
                if m {
                    assert_eq!(nearest_baud(got), b);
                }
                m
            };
            // The Arduino core picks U2X when normal mode is too far off.
            assert!(ok(false) || ok(true), "{b}");
            if b <= 115_200 {
                assert!(ok(false) && ok(true), "{b}");
            }
        }
    }

    #[test]
    fn baud_from_regs_matches_datasheet_formula() {
        // 16 MHz, UBRR 103 -> 9600 baud; U2X halves the divider; UBRR 0 -> 1 Mbaud.
        assert_eq!(baud_from_regs(false, 103, 16e6), 9615);
        assert_eq!(baud_from_regs(true, 207, 16e6), 9615);
        assert_eq!(baud_from_regs(false, 0, 16e6), 1_000_000);
        assert_eq!(baud_from_regs(true, 0, 16e6), 2_000_000);
    }

    #[test]
    fn serial_hello_text_reaches_log() {
        let h = EmulatorHandle::spawn();
        let hello =
            std::fs::read_to_string(root().join("firmware/out/serial_hello_uno.hex")).unwrap();
        load(&h, hello);
        h.send(Command::SetSpeed(MAX_SPEED));
        h.send(Command::Run);
        let mut log: Vec<u8> = Vec::new();
        let t = std::time::Instant::now();
        loop {
            let s = h.snapshot();
            log.extend(s.serial_tx.iter().filter(|b| b.usart == 0).map(|b| b.byte));
            if s.usart_count == 1 && log.windows(10).any(|w| w == b"Hello 42\r\n") {
                break;
            }
            assert!(t.elapsed() < Duration::from_secs(5), "no hello: {:?}", log);
            wait(10);
        }
        // serial_hello runs Serial.begin(9600): the snapshot must report it.
        let baud = h.snapshot().usart_baud;
        assert_eq!(baud.first().copied().flatten(), Some(9615));
        let text = String::from_utf8_lossy(&log).into_owned();
        assert!(text.contains("Hello 42\r\n"), "{text:?}");
    }

    #[test]
    fn serial_rx_command_reaches_usart() {
        use m2560::{UBRR0L, UCSR0A, UCSR0B, UDR0};
        const RXC: u8 = 1 << 7; // UCSRnA receive-complete flag
        const RXEN: u8 = 1 << 4; // UCSRnB receiver enable
                                 // Worker runs on this thread, so the Mcu can be inspected directly.
        let mut w = Worker::new(Arc::new(Mutex::new(Snapshot::default())));
        // Without a session the command is ignored.
        w.handle(Command::SerialRx {
            index: 0,
            bytes: b"x".to_vec(),
        });
        assert!(w.session.is_none());
        // A one-instruction spin loop (rjmp .-2). The blink program's startup code clears
        // UCSR0B, which would switch the receiver off before the byte arrives.
        w.handle(Command::Load {
            board_toml: root().join("boards/uno/board.toml"),
            hex: ":02000000FFCF30\n:00000001FF\n".into(),
        });
        let s = w.session.as_mut().expect("loaded");
        // 9600 baud at 16 MHz, 8N1, receiver on.
        s.mcu.cpu.write_data(UBRR0L, 103);
        s.mcu.cpu.write_data(UCSR0B, RXEN);
        w.handle(Command::SerialRx {
            index: 0,
            bytes: b"A".to_vec(),
        });
        // One 10-bit frame at this baud is 16 * 104 * 10 = 16640 cycles.
        let s = w.session.as_mut().expect("loaded");
        s.mcu.run_cycles(20_000).expect("run");
        assert!(s.mcu.cpu.read_data(UCSR0A) & RXC != 0, "RXC not set");
        assert_eq!(s.mcu.cpu.read_data(UDR0), b'A');
        // An index with no USART is ignored, not a panic.
        w.handle(Command::SerialRx {
            index: 7,
            bytes: b"B".to_vec(),
        });
        assert!(w.session.is_some());
    }

    fn hole(c: char, r: u32) -> Node {
        Node::Hole {
            breadboard: 0,
            hole: Hole::strip(c, r),
        }
    }
    fn wire(a: Node, b: Node) -> Wire {
        Wire { a, b }
    }
    fn bp(n: &str) -> Node {
        Node::BoardPin(n.into())
    }
    /// D13 -> LED -> 220 ohm -> GND, as in core/tests/e2e_circuit.rs.
    fn led_spec() -> CircuitSpec {
        let rail = |i| Node::Hole {
            breadboard: 0,
            hole: Hole::rail(RailSide::Bottom, Polarity::Minus, i),
        };
        let part = |id: &str, c: &str, h: &[(char, u32)]| PlacedComponent {
            id: id.into(),
            component: c.into(),
            holes: h.iter().map(|&(c, r)| (0, Hole::strip(c, r))).collect(),
        };
        CircuitSpec {
            breadboards: vec![BreadboardSpec::new(0, BreadboardPreset::Full)],
            wires: vec![
                wire(bp("D13"), hole('a', 10)),
                wire(bp("GND"), rail(0)),
                wire(hole('a', 14), rail(3)),
            ],
            components: vec![
                part("led1", "led", &[('b', 10), ('b', 11)]),
                part("r1", "resistor", &[('c', 11), ('c', 14)]),
            ],
        }
    }
    fn button_spec() -> CircuitSpec {
        CircuitSpec {
            breadboards: vec![BreadboardSpec::new(0, BreadboardPreset::Full)],
            wires: vec![
                wire(bp("D2"), hole('a', 10)),
                wire(bp("GND"), hole('a', 12)),
            ],
            components: vec![PlacedComponent {
                id: "btn".into(),
                component: "pushbutton".into(),
                holes: [('b', 10), ('c', 11), ('b', 12), ('c', 13)]
                    .iter()
                    .map(|&(c, r)| (0, Hole::strip(c, r)))
                    .collect(),
            }],
        }
    }
    fn led_b(h: &EmulatorHandle) -> Option<f32> {
        h.snapshot().leds.first().map(|l| l.brightness)
    }

    #[test]
    fn led_follows_slow_blink_and_averages_fast_blink() {
        // Slow (0.1x): a 1 ms toggle lasts 10 ms of wall time, so both states are visible.
        let h = EmulatorHandle::spawn();
        h.send(Command::SetCircuit {
            spec: Box::new(led_spec()),
            extra: vec![],
        }); // before Load
        load(&h, blink());
        h.send(Command::SetSpeed(0.1));
        h.send(Command::Run);
        let (mut hi, mut lo) = (false, false);
        for _ in 0..100 {
            wait(5);
            match led_b(&h) {
                Some(b) if b > 0.5 => hi = true,
                Some(b) if b < 0.05 => lo = true,
                _ => {}
            }
        }
        let s = h.snapshot();
        assert!(s.circuit_error.is_none(), "{:?}", s.circuit_error);
        assert!(hi && lo, "hi {hi} lo {lo}");
        assert!(s.leds[0].id == "led1" && s.circuit_warnings.is_empty());
        h.send(Command::Stop);
        // 1x: the 1 ms toggle is below the 2 ms slice, so brightness is an average.
        h.send(Command::SetSpeed(1.0));
        h.send(Command::Run);
        let mut sum = 0.0;
        let n = 60;
        for _ in 0..n {
            wait(5);
            sum += led_b(&h).unwrap_or(0.0);
        }
        let avg = sum / n as f32;
        assert!(avg > 0.1 && avg < 0.9, "avg {avg}");
    }

    /// Single digit, driven by a pin that is high for 25 % of each slice: the published value is
    /// exactly 0.25 of the full-scale segment brightness, whatever the chunk sizes.
    #[test]
    fn part_outputs_are_averaged_over_the_slice() {
        let digit: Vec<(char, u32)> = (30..40).map(|r| ('b', r)).collect();
        let spec = CircuitSpec {
            breadboards: vec![BreadboardSpec::new(0, BreadboardPreset::Full)],
            wires: vec![
                wire(bp("D13"), hole('a', 10)),
                wire(bp("GND"), hole('a', 32)),
            ],
            components: vec![
                PlacedComponent {
                    id: "d1".into(),
                    component: "seven-segment".into(),
                    holes: digit.iter().map(|&(c, r)| (0, Hole::strip(c, r))).collect(),
                },
                PlacedComponent {
                    id: "r1".into(),
                    component: "resistor".into(),
                    holes: vec![(0, Hole::strip('c', 10)), (0, Hole::strip('c', 36))],
                },
            ],
        };
        let mut w = Worker::new(Arc::new(Mutex::new(Snapshot::default())));
        w.handle(Command::SetCircuit {
            spec: Box::new(spec),
            extra: vec![],
        });
        w.handle(Command::Load {
            board_toml: root().join("boards/uno/board.toml"),
            hex: ":02000000FFCF30\n:00000001FF\n".into(),
        });
        assert!(w.snap.circuit_error.is_none(), "{:?}", w.snap.circuit_error);
        let chunk = |w: &mut Worker, hi: bool, n: u64| {
            let s = w.session.as_ref().unwrap();
            s.mcu.with_pins(|p| p.set_mcu(13, true, hi, false));
            w.live.as_mut().unwrap().after_chunk(&s.mcu, n);
        };
        // Full-scale value (instantaneous, no time accumulated yet).
        chunk(&mut w, true, 0);
        let full = w
            .live
            .as_ref()
            .unwrap()
            .circuit
            .state()
            .unwrap()
            .part_outputs["d1"]["seg_a"];
        assert!(full > 0.5, "full {full}");
        for round in 0..3 {
            // 25 % high (2500 cycles), 75 % low (7500 cycles), uneven chunks, ending low.
            chunk(&mut w, true, 1000);
            chunk(&mut w, false, 3000);
            chunk(&mut w, true, 1500);
            chunk(&mut w, false, 4500);
            w.refresh();
            let v = w.snap.part_outputs["d1"]["seg_a"];
            assert!(
                (v - 0.25 * full).abs() < 1e-9,
                "round {round}: {v} vs {}",
                0.25 * full
            );
        }
        // No chunks since the last publish: falls back to the instantaneous (low) value.
        w.refresh();
        assert!(w.snap.part_outputs["d1"]["seg_a"].abs() < 1e-6);
        // Ends high with no time accumulated: instantaneous full value.
        chunk(&mut w, true, 0);
        w.refresh();
        assert!((w.snap.part_outputs["d1"]["seg_a"] - full).abs() < 1e-9);
        // Zero-cycle chunks only: still the instantaneous value, no division by zero.
        chunk(&mut w, false, 0);
        chunk(&mut w, true, 0);
        w.refresh();
        assert!((w.snap.part_outputs["d1"]["seg_a"] - full).abs() < 1e-9);
    }

    /// Four-digit multiplexed display: each digit lit for its own share of the slice; the
    /// published value per digit is its time share, and the accumulators clear between slices.
    #[test]
    fn multiplexed_digits_average_to_their_duty() {
        let holes: Vec<(char, u32)> = (30..42).map(|r| ('b', r)).collect();
        let spec = CircuitSpec {
            breadboards: vec![BreadboardSpec::new(0, BreadboardPreset::Full)],
            wires: vec![
                wire(bp("D13"), hole('a', 10)),
                wire(bp("D2"), hole('a', 41)),
                wire(bp("D3"), hole('a', 38)),
                wire(bp("D4"), hole('a', 37)),
                wire(bp("D5"), hole('a', 35)),
            ],
            components: vec![
                PlacedComponent {
                    id: "disp".into(),
                    component: "seven-segment-4digit".into(),
                    holes: holes.iter().map(|&(c, r)| (0, Hole::strip(c, r))).collect(),
                },
                PlacedComponent {
                    id: "r1".into(),
                    component: "resistor".into(),
                    holes: vec![(0, Hole::strip('c', 10)), (0, Hole::strip('c', 40))],
                },
            ],
        };
        let mut w = Worker::new(Arc::new(Mutex::new(Snapshot::default())));
        w.handle(Command::SetCircuit {
            spec: Box::new(spec),
            extra: vec![],
        });
        w.handle(Command::Load {
            board_toml: root().join("boards/uno/board.toml"),
            hex: ":02000000FFCF30\n:00000001FF\n".into(),
        });
        assert!(w.snap.circuit_error.is_none(), "{:?}", w.snap.circuit_error);
        // Select digit `active` (its pin low, the others high) and credit `n` cycles.
        let step = |w: &mut Worker, active: usize, n: u64| {
            let s = w.session.as_ref().unwrap();
            s.mcu.with_pins(|p| {
                p.set_mcu(13, true, true, false);
                for (k, pin) in [2u8, 3, 4, 5].iter().enumerate() {
                    p.set_mcu(*pin, true, k != active, false);
                }
            });
            w.live.as_mut().unwrap().after_chunk(&s.mcu, n);
        };
        step(&mut w, 0, 0);
        let full = w
            .live
            .as_ref()
            .unwrap()
            .circuit
            .state()
            .unwrap()
            .part_outputs["disp"]["d1_a"];
        assert!(full > 0.0, "full {full}");
        // Equal time per digit: each digit averages to a quarter of full scale.
        for _ in 0..10 {
            for k in 0..4 {
                step(&mut w, k, 500);
            }
        }
        w.refresh();
        let o = &w.snap.part_outputs["disp"];
        for k in 1..=4 {
            let v = o[&format!("d{k}_a")];
            assert!(
                (v - 0.25 * full).abs() < 1e-9,
                "d{k}_a {v} vs {}",
                0.25 * full
            );
            for sg in ["b", "c", "d", "e", "f", "g", "dp"] {
                let key = format!("d{k}_{sg}");
                assert!(o[&key].abs() < 1e-6, "{key} {}", o[&key]);
            }
        }
        // Unequal time: digit 1 for 4000 of 16000 cycles, digit 2 for 12000 of 16000.
        // Passing here also shows the accumulators were cleared by the previous publish.
        for _ in 0..4 {
            step(&mut w, 0, 1000);
            step(&mut w, 1, 3000);
        }
        w.refresh();
        let o = &w.snap.part_outputs["disp"];
        assert!((o["d1_a"] - 0.25 * full).abs() < 1e-9, "d1_a {}", o["d1_a"]);
        assert!((o["d2_a"] - 0.75 * full).abs() < 1e-9, "d2_a {}", o["d2_a"]);
        assert!(o["d3_a"].abs() < 1e-6, "d3_a {}", o["d3_a"]);
    }

    #[test]
    fn button_changes_input_pin_and_survives_reset() {
        let mut w = Worker::new(Arc::new(Mutex::new(Snapshot::default())));
        w.handle(Command::SetCircuit {
            spec: Box::new(button_spec()),
            extra: vec![],
        });
        w.handle(Command::Load {
            board_toml: root().join("boards/uno/board.toml"),
            hex: ":02000000FFCF30\n:00000001FF\n".into(),
        });
        assert!(w.snap.circuit_error.is_none(), "{:?}", w.snap.circuit_error);
        let level = |w: &Worker| w.session.as_ref().unwrap().mcu.with_pins(|p| p.read_pin(2));
        // INPUT_PULLUP on D2.
        let pullup = |w: &Worker| {
            w.session
                .as_ref()
                .unwrap()
                .mcu
                .with_pins(|p| p.set_mcu(2, false, false, true))
        };
        pullup(&w);
        w.handle(Command::Run);
        w.slice();
        assert!(level(&w), "released reads high");
        w.handle(Command::SetInput {
            component_id: "btn".into(),
            input: "pressed".into(),
            value: 1.0,
        });
        w.slice();
        assert!(!level(&w), "pressed reads low");
        // Reset keeps the circuit and the held button.
        w.handle(Command::Reset);
        pullup(&w);
        w.slice();
        assert!(!level(&w), "still pressed after reset");
        w.handle(Command::SetInput {
            component_id: "btn".into(),
            input: "pressed".into(),
            value: 0.0,
        });
        w.slice();
        assert!(level(&w));
    }

    #[test]
    fn short_circuit_spec_reports_error_and_keeps_previous_circuit() {
        let h = EmulatorHandle::spawn();
        load(&h, blink());
        h.send(Command::SetCircuit {
            spec: Box::new(led_spec()),
            extra: vec![],
        });
        wait(100);
        assert!(h.snapshot().circuit_error.is_none());
        let bad = CircuitSpec {
            breadboards: vec![BreadboardSpec::new(0, BreadboardPreset::Full)],
            wires: vec![wire(bp("5V"), hole('a', 1)), wire(bp("GND"), hole('b', 1))],
            components: vec![],
        };
        h.send(Command::SetCircuit {
            spec: Box::new(bad),
            extra: vec![],
        });
        wait(100);
        let s = h.snapshot();
        assert!(s.circuit_error.unwrap().contains("short"), "no short error");
        assert!(s.loaded && s.leds.len() == 1, "previous circuit lost");
        // Unknown component / garbage spec must not panic either.
        let junk = CircuitSpec {
            breadboards: vec![],
            wires: vec![wire(bp("NOPE"), hole('z', 99))],
            components: vec![],
        };
        h.send(Command::SetCircuit {
            spec: Box::new(junk),
            extra: vec![],
        });
        wait(100);
        assert!(h.snapshot().loaded);
    }

    fn short_spec() -> CircuitSpec {
        CircuitSpec {
            breadboards: vec![BreadboardSpec::new(0, BreadboardPreset::Full)],
            wires: vec![wire(bp("5V"), hole('a', 1)), wire(bp("GND"), hole('b', 1))],
            components: vec![],
        }
    }

    /// Semantics: a failed SetCircuit keeps the last good spec and reports its error in
    /// circuit_error. Load resets the snapshot, so the stored good spec is rebuilt on Load and
    /// circuit_error is cleared by that successful rebuild.
    #[test]
    fn failed_set_circuit_keeps_last_good_spec_for_load() {
        let h = EmulatorHandle::spawn();
        load(&h, blink());
        h.send(Command::SetCircuit {
            spec: Box::new(led_spec()),
            extra: vec![],
        });
        wait(100);
        h.send(Command::SetCircuit {
            spec: Box::new(short_spec()),
            extra: vec![],
        });
        wait(100);
        let s = h.snapshot();
        assert!(s.circuit_error.unwrap().contains("short"), "no short error");
        assert_eq!(s.leds.len(), 1, "previous circuit lost");

        load(&h, blink());
        wait(100);
        let s = h.snapshot();
        assert!(s.loaded);
        assert_eq!(s.leds.len(), 1, "stored spec replaced by failed one");
        assert!(s.circuit_error.is_none(), "{:?}", s.circuit_error);
        // The LED still follows the pin after Load.
        h.send(Command::SetSpeed(0.1));
        h.send(Command::Run);
        let (mut hi, mut lo) = (false, false);
        for _ in 0..100 {
            wait(5);
            match led_b(&h) {
                Some(b) if b > 0.5 => hi = true,
                Some(b) if b < 0.05 => lo = true,
                _ => {}
            }
        }
        assert!(hi && lo, "LED not working after Load: hi {hi} lo {lo}");
    }

    #[test]
    fn missing_components_dir_names_path() {
        let dir = std::env::temp_dir().join(format!("pinboard-nocomp-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let board_dir = dir.join("boards/uno");
        std::fs::create_dir_all(&board_dir).unwrap();
        std::fs::copy(
            root().join("boards/uno/board.toml"),
            board_dir.join("board.toml"),
        )
        .unwrap();
        let h = EmulatorHandle::spawn();
        h.send(Command::SetCircuit {
            spec: Box::new(led_spec()),
            extra: vec![],
        });
        h.send(Command::Load {
            board_toml: board_dir.join("board.toml"),
            hex: blink(),
        });
        wait(100);
        let s = h.snapshot();
        let e = s.circuit_error.unwrap_or_default();
        let want = dir.join("components").display().to_string();
        assert!(e.contains(&want), "{e}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn solve_cost_does_not_break_max_speed() {
        let h = EmulatorHandle::spawn();
        h.send(Command::SetCircuit {
            spec: Box::new(led_spec()),
            extra: vec![],
        });
        load(&h, blink());
        h.send(Command::SetSpeed(MAX_SPEED));
        h.send(Command::Run);
        wait(500);
        let s = h.snapshot();
        eprintln!("max speed with circuit: {:.1} Mcycles/s", s.mcycles_per_s);
        assert!(s.mcycles_per_s > 0.0 && s.error.is_none());
        let t = Instant::now();
        h.send(Command::Stop);
        while h.snapshot().running {
            assert!(t.elapsed() < Duration::from_millis(500));
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    #[test]
    fn drop_joins_thread() {
        let h = EmulatorHandle::spawn();
        load(&h, blink());
        h.send(Command::Run);
        wait(20);
        drop(h); // would hang if the thread did not exit
    }
}

#[cfg(test)]
mod probe_tests {
    use super::*;
    use pinboard_core::circuit::{
        BreadboardPreset, BreadboardSpec, Hole, PlacedComponent, Polarity, RailSide, Wire,
    };

    fn root() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..")
    }
    fn hole(c: char, r: u32) -> Node {
        Node::Hole {
            breadboard: 0,
            hole: Hole::strip(c, r),
        }
    }
    fn rail(i: u32) -> Node {
        Node::Hole {
            breadboard: 0,
            hole: Hole::rail(RailSide::Bottom, Polarity::Minus, i),
        }
    }
    fn wire(a: Node, b: Node) -> Wire {
        Wire { a, b }
    }
    fn worker() -> Worker {
        let mut w = Worker::new(Arc::new(Mutex::new(Snapshot::default())));
        // 5V -> r1 -> mid (strip 13) -> r2 -> GND rail; strip 30 is bare, r3 floats.
        let part = |id: &str, a: (char, u32), b: (char, u32)| PlacedComponent {
            id: id.into(),
            component: "resistor".into(),
            holes: vec![(0, Hole::strip(a.0, a.1)), (0, Hole::strip(b.0, b.1))],
        };
        let spec = CircuitSpec {
            breadboards: vec![BreadboardSpec::new(0, BreadboardPreset::Full)],
            wires: vec![
                wire(Node::BoardPin("5V".into()), hole('a', 10)),
                wire(Node::BoardPin("GND".into()), rail(0)),
                wire(hole('a', 16), rail(3)),
            ],
            components: vec![
                part("r1", ('c', 10), ('c', 13)),
                part("r2", ('d', 13), ('d', 16)),
                part("r3", ('c', 40), ('c', 43)),
            ],
        };
        w.handle(Command::SetCircuit {
            spec: Box::new(spec),
            extra: vec![],
        });
        w.handle(Command::Load {
            board_toml: root().join("boards/uno/board.toml"),
            hex: ":02000000FFCF30\n:00000001FF\n".into(),
        });
        assert!(w.snap.circuit_error.is_none(), "{:?}", w.snap.circuit_error);
        w
    }
    fn probes(list: &[(&str, Node)]) -> Command {
        Command::SetProbes(
            list.iter()
                .map(|(k, n)| (k.to_string(), n.clone()))
                .collect(),
        )
    }

    #[test]
    fn probe_voltages_only_for_requested_nets() {
        let mut w = worker();
        assert!(
            w.snap.probe_voltages.is_empty(),
            "zero overhead without probes"
        );
        w.handle(probes(&[
            ("mid", hole('a', 13)),
            ("mid2", hole('e', 13)),
            ("src", Node::BoardPin("5V".into())),
            ("gnd", rail(2)),
            ("float", hole('a', 40)),
            ("bare", hole('a', 30)),
            (
                "nobb",
                Node::Hole {
                    breadboard: 7,
                    hole: Hole::strip('a', 1),
                },
            ),
        ]));
        let v = &w.snap.probe_voltages;
        assert_eq!(v.len(), 7);
        assert!((v["mid"].unwrap() - 2.5).abs() < 1e-3, "{:?}", v["mid"]);
        assert_eq!(v["mid"], v["mid2"], "one strip, one voltage");
        assert!((v["src"].unwrap() - 5.0).abs() < 1e-3);
        assert!(v["gnd"].unwrap().abs() < 1e-3);
        assert_eq!(v["float"], None);
        assert_eq!(v["bare"], None);
        assert_eq!(v["nobb"], None);
        // Stays correct across a run slice and a reset; clearing the list empties the map.
        w.handle(Command::Run);
        w.slice();
        assert!((w.snap.probe_voltages["mid"].unwrap() - 2.5).abs() < 1e-3);
        w.handle(Command::Reset);
        assert!((w.snap.probe_voltages["mid"].unwrap() - 2.5).abs() < 1e-3);
        w.handle(Command::SetProbes(vec![]));
        assert!(w.snap.probe_voltages.is_empty());
    }

    #[test]
    fn probes_without_a_circuit_read_open() {
        let mut w = Worker::new(Arc::new(Mutex::new(Snapshot::default())));
        w.handle(probes(&[("a", Node::BoardPin("5V".into()))]));
        assert_eq!(w.snap.probe_voltages["a"], None);
    }
}

#[cfg(test)]
mod trace_tests;
