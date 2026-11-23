//! Emulator thread. `Mcu` is `!Send`, so it is built and lives inside the thread; the UI talks
//! to it through [`EmulatorHandle`] (commands in, latest-wins [`Snapshot`] out).
use crate::state::MAX_SPEED;
use pinboard_core::board::Board;
use pinboard_core::mcu::assemble::{mcu_for_board, McuHandles, McuOptions};
use pinboard_core::mcu::regmap_atmega2560 as m2560;
use pinboard_core::mcu::Mcu;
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
/// Largest wall-clock gap credited to the emulator in one pass (no catch-up burst).
const MAX_DT: Duration = Duration::from_millis(10);
/// Backlog kept after a slice, in seconds of emulated time at the current speed.
const MAX_BACKLOG_S: f64 = 0.01;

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
    /// External digital stimulus on an Arduino pin (`None` releases it).
    SetPin {
        pin: u8,
        level: Option<bool>,
    },
    SetAnalog {
        pin: u8,
        volts: f32,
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

#[derive(Debug, Clone, Default)]
pub struct Snapshot {
    pub loaded: bool,
    pub running: bool,
    pub cycles: u64,
    pub sim_seconds: f64,
    pub pins: Vec<PinState>,
    /// Level changes per pin since load/reset.
    pub toggles: Vec<u64>,
    /// Filled by the circuit integration later (LED brightness 0..=1).
    #[allow(dead_code)]
    pub leds: Vec<f32>,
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
    thread: Option<JoinHandle<()>>,
}

impl EmulatorHandle {
    pub fn spawn() -> Self {
        let (tx, rx) = channel();
        let shared = Arc::new(Mutex::new(Snapshot::default()));
        let s2 = shared.clone();
        let thread = std::thread::Builder::new()
            .name("emulator".into())
            .spawn(move || Worker::new(s2).run(rx))
            .expect("spawn emulator thread");
        EmulatorHandle {
            tx: Some(tx),
            shared,
            thread: Some(thread),
        }
    }

    pub fn send(&self, c: Command) {
        if let Some(tx) = &self.tx {
            let _ = tx.send(c);
        }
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
}

struct Worker {
    shared: Arc<Mutex<Snapshot>>,
    session: Option<Session>,
    snap: Snapshot,
    speed: f32,
    owed: f64,
    last: Instant,
    rate_t: Instant,
    rate_c: u64,
}

impl Worker {
    fn new(shared: Arc<Mutex<Snapshot>>) -> Self {
        Worker {
            shared,
            session: None,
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
                std::thread::sleep(Duration::from_millis(1));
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
                        mcu_for_board(&b, McuOptions::default()).map_err(|e| e.to_string())
                    })
                    .and_then(|(mut mcu, handles)| {
                        mcu.load_hex(&hex).map_err(|e| e.to_string())?;
                        Ok(Session { mcu, handles })
                    });
                match built {
                    Ok(s) => {
                        self.session = Some(s);
                        self.snap.loaded = true;
                        self.refresh();
                    }
                    Err(e) => self.fail(e),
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
                    self.snap.error = None;
                    self.owed = 0.0;
                    self.rate_c = 0;
                    self.refresh();
                }
            }
            Command::SetSpeed(v) => self.speed = v.max(0.0),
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
        let res = if self.speed >= MAX_SPEED {
            let t = Instant::now();
            let mut r = Ok(());
            while t.elapsed() < SLICE {
                if let Err(e) = s.mcu.run_cycles(CHUNK) {
                    r = Err(e.to_string());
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
                let n = (self.owed as u64).min(CHUNK);
                let start = s.mcu.cpu.cycles;
                if let Err(e) = s.mcu.run_cycles(n) {
                    r = Err(e.to_string());
                    break;
                }
                self.owed -= (s.mcu.cpu.cycles - start) as f64;
            }
            // Drop backlog beyond one capped pass so a slow host never catches up in a burst.
            self.owed = self.owed.min(CLOCK_HZ * MAX_BACKLOG_S * self.speed as f64);
            r
        };
        self.refresh();
        let el = self.rate_t.elapsed().as_secs_f64();
        if el >= 0.25 {
            self.snap.mcycles_per_s = (self.snap.cycles - self.rate_c) as f64 / el / 1e6;
            self.rate_t = Instant::now();
            self.rate_c = self.snap.cycles;
        }
        res
    }

    /// Copy emulator state into the snapshot.
    fn refresh(&mut self) {
        let Some(s) = self.session.as_mut() else {
            return;
        };
        self.snap.cycles = s.mcu.cpu.cycles;
        self.snap.sim_seconds = s.mcu.cpu.cycles as f64 / CLOCK_HZ;
        let (pins, events) = s.mcu.with_pins(|p| {
            let ev = p.drain_events();
            let v: Vec<PinState> = (0..p.len() as u8)
                .map(|i| PinState {
                    driven: p.pin(i).filter(|x| x.output).map(|_| p.read_pin(i)),
                    level: p.read_pin(i),
                })
                .collect();
            (v, ev)
        });
        if self.snap.toggles.len() != pins.len() {
            self.snap.toggles = vec![0; pins.len()];
        }
        for e in events {
            if let Some(t) = self.snap.toggles.get_mut(e.pin as usize) {
                *t += 1;
            }
        }
        self.snap.pins = pins;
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
        wait(300);
        let s = h.snapshot();
        assert!(s.running && s.error.is_none(), "{:?}", s.error);
        // ~0.3 s * 16 MHz = 4.8M cycles; generous tolerance for loaded machines.
        assert!(s.cycles > 1_000_000 && s.cycles < 6_000_000, "{}", s.cycles);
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
        for speed in [50.0_f32, 99.0] {
            let h = EmulatorHandle::spawn();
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
            assert!(ms < 50.0, "stop took {ms:.1} ms at {speed}x");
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
    fn baud_from_regs_matches_datasheet_formula() {
        // 16 MHz, UBRR 103 -> 9600 baud; U2X halves the divider; UBRR 0 -> 1 Mbaud.
        assert_eq!(baud_from_regs(false, 103, 16e6), 9615);
        assert_eq!(baud_from_regs(true, 207, 16e6), 9615);
        assert_eq!(baud_from_regs(false, 0, 16e6), 1_000_000);
        assert_eq!(baud_from_regs(true, 0, 16e6), 2_000_000);
    }

    #[test]
    fn serial_hello_text_reaches_log() {
        use crate::ui::serial::SerialLog;
        let h = EmulatorHandle::spawn();
        let hello =
            std::fs::read_to_string(root().join("firmware/out/serial_hello_uno.hex")).unwrap();
        load(&h, hello);
        h.send(Command::SetSpeed(MAX_SPEED));
        h.send(Command::Run);
        let mut log = SerialLog::default();
        let t = std::time::Instant::now();
        loop {
            let s = h.snapshot();
            log.extend(&s.serial_tx);
            if s.usart_count == 1 && log.bytes(0).windows(10).any(|w| w == b"Hello 42\r\n") {
                break;
            }
            assert!(
                t.elapsed() < Duration::from_secs(5),
                "no hello: {:?}",
                log.bytes(0)
            );
            wait(10);
        }
        // serial_hello runs Serial.begin(9600): the snapshot must report it.
        let baud = h.snapshot().usart_baud;
        assert_eq!(baud.first().copied().flatten(), Some(9615));
        let text = String::from_utf8_lossy(&log.bytes(0)).into_owned();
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

    #[test]
    fn drop_joins_thread() {
        let h = EmulatorHandle::spawn();
        load(&h, blink());
        h.send(Command::Run);
        wait(20);
        drop(h); // would hang if the thread did not exit
    }
}
