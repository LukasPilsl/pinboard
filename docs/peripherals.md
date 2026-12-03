# Peripheral framework (`core/src/mcu/`)

`Mcu` owns a `Cpu`, a list of `Box<dyn Peripheral>`, one `IrqController` and one `PinBus`.
`Mcu::step()` runs one CPU step (an instruction or an interrupt entry), then calls
`tick(cycles, ctx)` on every peripheral with the exact cycles that step consumed (1 to 5, so
timers must advance arithmetically, never "one per call"). `Mcu::run_cycles(n)` loops `step`.
Registers read mid-instruction show the state from the start of that instruction.

## Adding a peripheral (one file: `core/src/mcu/<name>.rs`)

1. `pub mod <name>;` in `mcu/mod.rs`. Do not touch other peripherals' files.
2. Implement `Peripheral`:
   - `addresses()`: data-space ranges you own (use the constants in `regmap_atmega328p.rs` /
     `regmap_atmega2560.rs`; both list every register of the Register Summary).
   - `read(addr, stored, ctx)` / `write(addr, value, stored, ctx)`: return the byte to give
     the CPU / to store. Defaults are plain RAM. Keep your own state; `stored` is the shadow.
   - `write_bit(addr, bit, set, stored, ctx)`: SBI/CBI hook (only I/O addresses 0x20..=0x3F are
     reachable). Real hardware writes only the addressed bit. Default is read-modify-write via
     `read`/`write`. Override for write-1-to-clear flag registers (TIFRn, EIFR, PCIFR) and PINx:
     SBI must write only `1 << bit` (CBI writes 0: no effect, return the current value), so other
     set flags are not cleared.
   - `tick(cycles, ctx)`: advance time; `ctx.irq` and `ctx.pins` are shared state.
   - `on_irq_ack(vector, ctx)`: the CPU took your vector; clear your hardware flag (TIFR bit).
   - `reset()`: power-on state.
3. Build with `Mcu::new(cpu, vec![Box::new(MyPeripheral::new(..)), ..])`.
4. Test through `Mcu` (see `core/tests/mcu_framework.rs` for a minimal example).

## Address ownership

No two peripherals may own the same address. `Mcu::new` returns
`McuError::AddressConflict` (or `AddressOutOfRange` for addresses outside
`0x20..=ext_io_end`). Split shared register blocks by function, not by chip (e.g. TIMSK0 and
TIFR0 belong to the Timer0 peripheral, not to a generic interrupt-mask peripheral).
Addresses nobody owns are plain RAM. SREG, SP, RAMPZ and EIND belong to the CPU.

## Interrupts

Vector numbers are 0-based: 0 is reset, 1 is INT0 (datasheet "Vector No." minus 1); vector `n`
is at word `n * 2` on both chips. `VEC_*` constants live in the regmaps. The peripheral
owns its enable bit (xxIE) and flag bit: call `ctx.irq.raise(v)` only when flag and enable are
both set, and `ctx.irq.clear(v)` when either is cleared by software. The lowest pending vector
wins. The CPU takes it when SREG.I is set and no SEI/RETI delay is active: entry costs 4 cycles
(328P, 2-byte PC) or 5 (2560, 3-byte PC), clears SREG.I, pushes the PC and jumps. One more
instruction runs after SEI and after RETI before the next interrupt can be taken.

## Pins

`PinBus` is indexed by Arduino digital pin (Mega analog A0..A15 = 54..69). Peripherals call
`pins.set_mcu(pin, output, level, pullup)` (GPIO) and `pins.read_pin(pin)` /
`pins.read_analog(pin)` (inputs, ADC). The breadboard/GUI side calls `Mcu::with_pins` to
`set_external(pin, Some(level))`, `set_external_analog(pin, volts)` and `drain_events()` to
see MCU output changes (`PinEvent { pin, driven }`, `driven: None` = input/hi-Z).

Alternate functions (timer OCn outputs, later USART/SPI/TWI) take over an output with
`pins.set_override(pin, Some(level))` and release it with `pins.set_override(pin, None)`. As on
hardware, the override beats the PORTx level only while DDR marks the pin as an output; the
PORT level is kept and applies again after release. The effective driven level is what
`read_pin` returns and what `PinEvent` reports, and events fire only when that level changes.
`reset()` clears all overrides.

An alternate function that also owns the pin's direction (USART TX: the transmitter forces the
pin to an output while TXEN is set) uses `pins.set_alt_drive(pin, Some(level), back)` and
`set_alt_drive(pin, None, 0)`. It beats DDR, PORT and override, and `PinBus::driven_level(pin)`
gives the effective level (`None` = input). `back` stamps the change that many bus cycles before
now in the edge log and duty timing: a peripheral ticked in a lump of N cycles knows the exact
offset of its edge, so a trace is cycle-exact even when the lump is longer than one instruction.
The USART makes the next bit boundary an event (`cycles_until_event`), so only transmitting
costs extra ticks. The USART owns the pin only in asynchronous mode (UCSRnC UMSEL = 00); in
synchronous or SPI-master mode the pin returns to its PORT/DDR state (XCK and MSPIM pin modelling
is out of scope). SPI (SCK/MOSI) and TWI (SDA/SCL) do not drive their pins yet.

## Notes

- `Mcu` is single-threaded (`Rc<RefCell<..>>` inside); run it on one thread.
- Peripherals must not depend on GUI crates; `core` stays MIT OR Apache-2.0.

## Assembling a board (`mcu/assemble.rs`)

`mcu_for_board(&Board, McuOptions) -> Result<(Mcu, McuHandles), AssembleError>` builds the CPU
plus GPIO, Timer0, Timer2, all Timer16, USART0 (328P) or USART0-3 (2560), ADC (AVCC and AREF
default 5.0 V), SPI and TWI with the vectors of the right regmap. `McuHandles` holds
`usarts[i]` (host side of USARTi), `spi` and `twi` (attach devices). `Mcu::load_hex(text)` loads
an Intel HEX image. Unknown `board.mcu` gives `AssembleError::UnsupportedMcu`. End-to-end tests
with real Arduino firmware: `core/tests/e2e_firmware.rs` (sketches in `firmware/`).
