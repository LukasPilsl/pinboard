# Circuit layer and DC solver (`core/src/circuit/`)

`Circuit::build(&Board, &ComponentLibrary, &CircuitSpec)` joins the board header pins, breadboards, wires and
placed components into one netlist (`netlist.rs`). `CircuitSpec` (serde) holds `breadboards` (a list of `BreadboardSpec`: id, preset, origin, rotation; see docs/breadboard.md, "Several breadboards"), `wires` and
`components: Vec<PlacedComponent { id, component, holes }>`; `holes` has one `(breadboard, Hole)` per pin in the
component's pin order. `build_with` takes `SolverOptions`.

## Model (DC only, f64, units V / ohm / mA)
- Rails (fixed voltage): GND 0 (reference), 5V = `vcc`, 3V3, VIN, IOREF, taken from board pins of those names.
- MCU output pin: Thevenin source (5 V or 0) behind `pin_out_ohm` (25). Input: `hiz_ohm` (1e9) to ground, or with
  pull-up enabled 35 kOhm to 5 V. Pins on nets with nothing else attached are skipped.
- Resistor: `resistance_ohm`. Jumper: 0 ohm, nets merged before solving (current reported as 0).
- Pushbutton: a1-a2 and b1-b2 are merged; side a to b is `button_closed_ohm` (0.01) when pressed
  (inverted if `normally_open = false`), else `button_open_ohm` (1e12). `set_pressed(id, bool)`.
- Potentiometer: two resistors a-wiper and wiper-b (each at least 0.01 ohm); `set_position(id, 0..1)`. With a to GND and b to 5 V the wiper reads position x 5 V, which the circuit pushes to an analog pin.
- LED: piecewise-linear diode. Off below Vf (leakage 1e-12 S), on above it with `series_resistance_ohm`.
  Iterates on the on/off states; more than `max_iterations` (50) gives `SolveError::NoConvergence`.
  Brightness = clamp(I / `max_current_ma`, 0, 1).
- K1 solver elements (`Element` in `solver.rs`; the LED keeps its own `Led` variant, unchanged):
  - `Diode { anode, cathode, vf, rs, vz: Option, rz }`: piecewise linear, three states chosen from the
    anode-cathode voltage `d`: forward (`d > vf`, slope 1/`rs`), off (leakage 1e-12 S), and with `vz` set
    breakdown (`d < -vz`, slope 1/`rz`), which makes a zener. Part type `diode` (TOML keys
    `forward_voltage_v`, `series_resistance_ohm`, `breakdown_voltage_v`, `breakdown_resistance_ohm`) serves
    `diode`, `diode-schottky` and `diode-zener`. Not exponential: it matches Shockley within 10 percent from 1 mA up.
  - `Switch { a, b, on_ohm, off_ohm, control }`: `SwitchControl::Closed(bool)` (set by the part from an input)
    or `Voltage { pos, neg, close_above, open_below }` (hysteresis band). The hysteresis state starts OFF (open)
    on every solve and does not persist across solves, so a switch in its dead band is open. No shipped part
    uses `Voltage`. Part type
    `switch`: two pins `a`,`b` = SPST, three pins `com`,`a`,`b` = SPDT; input `position` 0/1
    (`set_input(id, "position", v)`). Resistances default to the button values.
  - `Source { node, reference, volts, ohm, supply: Option<Supply> }`: Thevenin source measured against another
    node. With `supply { pos, neg, min_v }` it exists only while V(pos) - V(neg) >= `min_v`, else the node is
    high impedance (and floats). Part type `tmp36` uses it (0.5 V + 10 mV/degC, 2.7 V supply, 50 ohm; input
    `temperature` slider 0..1 = -40..125 degC, default 25).
  - Bad values (NaN, non-positive resistance, node out of range) give `InvalidValue`; state flip-flops give
    `NoConvergence` after `max_iterations`; neither panics and no NaN leaves the solver.
- K2 floating source: `Battery { pos, neg, volts, ohm }` is a voltage source between any two nets behind a series
  resistance, stamped as its Norton equivalent (no extra unknown, so the matrix stays as before). Rules:
  - Minus on board GND (or any rail): the battery rides on that reference, nothing special.
  - No rail or MCU pin in the island (battery plus its load only): the island is referenced to the battery,
    the first battery's minus reads 0 V and the nets are not reported floating. A lone battery is fine: plus
    reads its voltage, minus 0 V, no load current.
  - A resistor island with no source stays floating (`net_voltages` = `None`), as before.
  - Parallel and series batteries just add as Thevenin sources; a battery whose internal drop exceeds 25 percent
    of its voltage (shorted, charged by a stiffer source, or fighting a USB 5 V rail) is listed in
    `CircuitState::overloaded_sources` (`solver::battery_overloaded`). The result stays finite, no error.
  - Pin over-voltage is not modelled: a 9 V net on an analog pin reads 9 V on the pin bus (the ADC clamps to 1023);
    there are no pin protection diodes.
  - Part type `battery` (`voltage_v`, `internal_resistance_ohm`; pins `plus`, `minus`; output `volts`) serves
    `battery-9v` (9 V, 1.5 ohm), `battery-2xaa` (3 V, 0.3 ohm), `battery-4xaa` (6 V, 0.6 ohm),
    `battery-coin-cr2032` (3 V, 15 ohm). Part type `power_supply` (`max_voltage_v` 12, `output_ohm` 0.05; input
    `voltage` slider 0..1 = 0..12 V, default 5 V) serves `power-supply`. Internal resistances are UNVERIFIED.
- K3 active elements (piecewise linear or Newton, all inside the same iteration loop; circuits without them solve
  to exactly the same bits as before, see `core/tests/circuit_k3_equiv.rs`):
  - `Bjt { c, b, e, pnp, vbe, rb, beta, vce_sat, rsat }`: no Gummel-Poon. Base-emitter is a diode (knee `vbe`,
    slope 1/`rb`). Three states: cut off (base junction below its knee, only 1e-15 S leakage), active (collector
    current = `beta` x base current, an ideal current-controlled source) and saturated (collector-emitter is
    `vce_sat` behind `rsat`, entered when that line would carry less than `beta` x base current, so
    Ic = min(beta x Ib, (Vce - vce_sat) / rsat)). `pnp` mirrors all voltages. Reported current: collector to emitter.
    No Early effect, no base-collector junction, no temperature. Part type `bjt` (`polarity`, `base_emitter_voltage_v`
    0.65, `base_resistance_ohm` 5, `beta`, `saturation_voltage_v` 0.2, `saturation_resistance_ohm` 1) serves
    `npn-2n2222` (beta 150, pins E B C), `npn-bc547` (beta 200, pins C B E), `pnp-2n3906` (beta 120, pins E B C).
  - `Mosfet { d, g, s, pmos, vth, kp }`: Shichman-Hodges level 1 (cutoff below `vth`; triode Id = kp (Vov Vds - Vds^2/2);
    saturation Id = kp/2 Vov^2; both times 1 + 0.01 Vds), with kp in A/V^2 including W/L. Drain and source swap when the
    channel reverses. No gate current, no body diode, no capacitance, enhancement mode only. Solved by Newton on the
    operating point (linearised stamp from the last iterate, steps limited to 3 V, halved after 25 iterations).
    Part type `mosfet` takes the datasheet numbers `threshold_voltage_v` (magnitude), `rds_on_ohm` at `rds_on_vgs_v` and
    derives kp = 1 / (rds_on x (vgs - vth)): `mosfet-n-2n7000` (2.1 V, 5 ohm at 4.5 V, S G D), `mosfet-n-irlz44n`
    (1.5 V, 0.022 ohm at 5 V, G D S), `mosfet-p-irf9540` (3 V, 0.117 ohm at 10 V, G D S).
  - `OpAmp { inp, inn, out, vpos, vneg, gain, rout, drop_hi, drop_lo, min_supply }`: VCVS `gain` x (V+ - V-) about the middle
    of the output range, behind `rout`, clamped to [Vneg + `drop_lo`, Vpos - `drop_hi`] (LM358: Vcc - 1.5 V and 0.02 V; the
    TOML option `rail_to_rail = true` makes both drops 0.05 V). Inputs draw nothing, no offset, so an unused amplifier with
    equal inputs idles mid-range. Output is high impedance below `min_supply` (3 V). The output current is drawn from
    Vpos when sourcing and returned to Vneg when sinking. Output current limit: `source_limit` and `sink_limit` (A; TOML
    `source_limit_ma` default 30, `sink_limit_ma` default 20, LM358 typical, UNVERIFIED) turn the output into a constant
    current source at the limit when the unlimited solution would exceed it (`I = clamp((target - Vout) / rout, -sink,
    source)`, continuous). A new limit is only judged when the clamp region did not change on that pass, and a limit is
    left through the unlimited state, never straight into the opposite limit. A follower of 5 V from 9 V into 10 ohm
    therefore holds 0.3 V / 30 mA instead of 125 mA; circuits below the limits solve exactly as without it. A clamped output leaves its clamp through the linear region
    (a stable follower never bangs between the rails). Part type `opamp` (DIP-8 `opamp-lm358`, two amplifiers
    on shared supply pins out1 in1- in1+ gnd in2+ in2- out2 vcc; outputs `out1_volts`, `out2_volts`).
  - `Regulator { vin, gnd, out, volts, dropout, rout, ilimit, iq }`: out = min(`volts`, Vin - `dropout`) above `gnd` behind
    `rout`; constant current limit `ilimit` (the output sags); cannot sink current; off when Vin - gnd <= dropout; input
    current = output current + `iq` (constant above 1 V of input, linear below so a floating GND pin settles near the
    input). Part type `regulator` serves `lm7805` (5 V, 2 V, 0.1 ohm, 1 A, 5 mA; pins in gnd out). Needs an input source
    (battery or bench supply); no thermal shutdown, no reverse protection. Output `out_volts`.
  - Convergence: all state changes are decided from the previous solution. A transistor leaves cutoff only through
    the active state, and only one transistor may turn on per pass (lowest index first), so a symmetric flip-flop
    latches with the lower-numbered transistor on instead of stalling at its unstable middle point. A repeated state
    vector (a cycle) or more than 25 iterations switches to serial updates (one change per pass). Still
    unsettled after `max_iterations`: `NoConvergence`, never NaN or a panic. A random sweep of 4000 wired circuits
    mixing every K3 element converges in about 96 percent; the rest are positive-feedback or conflicting nets.
  - Flip-flop winner rule: in a multistable circuit (cross-coupled BJTs, a latch) the first part in spec/placement
    order turns on. This is deterministic across rebuilds while the spec order is stable; with the elements reversed
    0.4 percent of random converged circuits land in a different stable state (multistable circuits only).
  - No hysteresis: the solver is stateless, so a CMOS two-inverter latch or an op-amp Schmitt trigger inside its
    hysteresis window returns the unstable midpoint instead of one of the rails (the previous state is not remembered).
  - MOSFETs have no body diode: with the gate below threshold a reversed Vds conducts nothing (a real part would
    conduct through its body diode at about 0.7 V); only a turned-on channel conducts, in either direction. The
    inductive-load path belongs to K4.
  - `NoConvergence` surfaces as a `circuit:` error line (`Snapshot::circuit_error`, from `Live::after_chunk` in
    `engine/src/emulator.rs`); the simulation keeps running with the last solved state.
  - Known limits: no transient behaviour, no Early effect or beta roll-off, no flyback, MOSFET body diode absent (an
    inductive load needs the K4 diode path later), op-amp bandwidth and slew are infinite.
- Every node gets 1e-12 S to ground, so floating subnets give 0 V instead of a singular matrix.

## Outputs (`CircuitState`)
`net_voltages` (per netlist net id, `None` = floating, i.e. no path of at least 0.1 uS to a source; nets touched only by one driven or pulled-up MCU pin are not solved, `Circuit::voltage` reads their unloaded level 0 / VCC from `CircuitState::lone_pin_volts` instead),
`component_ma` (a->b, anode->cathode), `led_brightness`, `mcu_pin_ma` (positive = pin sources current),
`overcurrent` (pins above `overcurrent_ma`, 40), `floating_nets`, `iterations`.

## Options and limits (`SolverOptions`)
`pin_out_ohm`, `hiz_ohm`, `pullup_ohm`, `vcc`, `v3v3`, `vin` (5), `ioref`, `button_*_ohm`, `max_iterations`,
`max_nets` (256, counted after merging, only nets that touch an element; more is `TooManyNets`),
`overcurrent_ma`. Resistances must be finite and > 0 (clamped to 1e-6..1e15); NaN/inf give `InvalidValue`.
Dense Gaussian elimination, O(n^3) with n <= 256: fine per pin change, not per instruction.
`build` rejects rails of different voltage on one net (`ShortCircuit`, jumpers and buttons included).
Dynamic parts such as bounce, capacitors or inductors are not modelled.

## Coupling to the MCU
`circuit.update(&mut PinBus)` or `circuit.update_mcu(&Mcu)`:
1. Returns `Ok(false)` at once unless `PinBus::version()` changed or a button moved.
2. Otherwise solves with the current pin drive state (`read_pin`, direction, pull-up).
3. For every input pin: digital `set_external` (>= 0.6 VCC high, <= 0.3 VCC low, in between keeps the previous
   level, floating = `None`), and `set_external_analog(pin, volts)` on analog-capable pins.
Call it after `Mcu::step` when `drain_events()` is non-empty (see `core/tests/e2e_circuit.rs`).
Feedback limit: the CPU sees pushed levels from its next instruction (one-step lag), and the circuit never
changes what an output pin drives, so no MCU/circuit iteration is needed. Output pins ignore `external`.
Not covered yet: an INPUT_PULLUP button end to end with firmware (unit-tested on `PinBus` only).

## K5: timed parts (`core/src/circuit/timed.rs`)
Parts that observe or generate pin timing (servo, 74HC595, HC-SR04, rotary encoder, bouncing pushbutton) use one
mechanism, built on the oscilloscope's edge log, not a parallel one.
- **Part hooks** (`PartModel`, all default no-ops): `timed_capable`, `timed_now(inputs)` (does the part need the
  timed loop right now), `on_input(name, value, t)`, `observe(pin voltages, vcc, t) -> drive_changed`,
  `advance(t)`, `next_event()`, `fire(t) -> drive_changed`, `timed_outputs()`. A part keeps its own state and its
  `stamp` reads it (digital outputs are `Element::Source`s, 25 ohm, gated by a `Supply`, so an unpowered chip is open:
  a high is the part's own VCC net behind the resistance, a low is its GND net, so a chip on 3.3 V outputs 3.3 V).
  Input thresholds use the part's own supply (`part::supply_of`, VCC net minus GND net: 0.6 and 0.3 of that), not
  the board's. Times are absolute bus cycles (`PinBus::now`, 16 MHz), independent of wall clock and
  the speed slider.
- **Loop** (`Circuit::run_timed(&mut Mcu, cycles)`): the MCU runs to the next scheduled part event (or the end of the
  call); the pin edge log is then replayed in time order merged with due events; after each distinct time the
  circuit is solved with that instant's pin state and part drive, each timed part observes the net voltages of its
  pins (logic level via `part::schmitt`: high at 0.6 VCC, low at 0.3 VCC, hysteresis, floating keeps the previous
  level) and a part whose drive changed makes the loop solve again (a cascade 595 Q7S into the next SER settles in
  one instant, and all parts sample from the same pre-change solve, like the chip). Finally `Circuit::update`
  pushes levels to MCU input pins.
- **Exactness:** a scheduled change lands on the first instruction boundary at or after its cycle (at most 4 cycles,
  0.25 us, late for the MCU, exact in the part's own timeline); widths measured from edges are exact to the cycle.
  The result does not depend on how a run is split into calls: the MCU runs to an absolute target, never past the
  next scheduled part event, and in steps no longer than the shortest reaction delay of any part
  (`PartModel::min_event_latency`, HC-SR04: trigger fall to echo rise, less the longest instruction), so an event a
  part is about to schedule from an edge in the same call is known before the MCU reaches its cycle. Pinned for
  calls of 1, 37, 777, 4000, 5000 and 100000 cycles.
- **Equal timestamps:** at one cycle the pin edges are applied first, then the part events (`te <= x`), so a part
  reacts to the MCU's state of that very cycle before its own event fires.
- **Guards:** a part whose `fire` never clears its event ends the call with `RunError::StuckEvent` (after 10000 firings
  in one service), and a cascade that still changes after `SETTLE_PASSES` (8) solves ends it with
  `RunError::SettleLimit`; the engine shows both as `circuit: ...` errors. Never an infinite loop.
- **Zero overhead without timed parts:** the engine calls `run_timed` only while `Circuit::timed_active()`; otherwise
  it is the old `run_cycles` + `update` path (no edge log, no extra solves). The edge log is switched on by the loop
  only while active (and handed to the scope through `set_keep_edges`/`take_kept_edges`).
  Idle encoder and pushbutton are not active; servo, 74HC595 and HC-SR04 are while on the board.
- **Limits:** one solve per distinct edge time (a 74HC595 shifted at full speed costs about one solve per
  pin edge); the oscilloscope shows part-driven nets at chunk resolution (125 us), MCU pins exactly.
  Input changes made between runs are dated at the bus time of the last `Circuit::update` or service (kept current
  on the plain path too) and the engine calls `Circuit::sync_clock` with the exact bus time before every `SetInput`,
  so an idle encoder or button turns into edges from "now", not from the past. When a circuit is replaced the engine
  calls `Circuit::release` so the edge log is off again unless the scope needs it.
- **Parts:** `servo` (pins in lead order `gnd`, `vcc`, `signal` = brown, red, orange; pulse 544 to 2400 us = 0 to 180 deg like the Arduino `Servo` library, 600 deg/s, holds without
  pulses, outputs `angle`, `target`, `pulse_us`, `active`), `74hc595` (`ser srclk rclk oe srclr q0..q7 q7s`), `hc-sr04`
  (input `distance_cm` 2..400, echo 0.3 ms after a trigger of at least 10 us, width 58.3 us per cm),
  `rotary-encoder` (input `position` 0..100, one quadrature cycle of 4 transitions 1 ms apart per detent, A leads B
  clockwise; `pressed` for SW), `pushbutton` input `bounce_ms` (0..50) or TOML `bounce_ms`: seeded chatter (id hash)
  of 1, 3 or 5 toggles inside the window, ending on the new state; off by default and then byte-identical.
