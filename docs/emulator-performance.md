# Emulator performance

Benchmark: `cargo run --release -p pinboard-engine --example bench` (dev profile: omit `--release`).
It measures, per board and sketch (`firmware/out/*.hex`): the bare CPU loop, `Mcu::run_cycles`
with all peripherals, the full emulator thread at max speed, and the emulator thread with the
D13 -> LED -> 220 ohm circuit. Machine: Apple M2, rustc 1.94.0, macOS. Numbers are Mcycles/s
(real time on the 16 MHz AVR = 16). Noisy by about 10 %.

| Release, Mcycles/s | before | after |
|---|---|---|
| Uno blink_classic, CPU only | 129 | 106-123 (noise) |
| Uno blink_classic, Mcu + peripherals | 35 | 95 |
| Uno blink_classic, emulator thread | 20 | 97 |
| Uno blink_classic, emulator + LED circuit | 15 | 94 (5.9x real time) |
| Mega blink_classic, emulator + LED circuit | 10 | 76 |
| Uno serial_hello, emulator + LED circuit | 14 | 97 |

Dev profile (unoptimised build, noisy): Uno blink + circuit 2.1 -> 4.2, Uno serial 2.2 -> 5.8,
Mega blink 0.7 -> 4.0. No regression.

## What was slow

1. Every instruction ticked every peripheral (10 on the Uno, 17 on the Mega) through dynamic
   dispatch, although almost all are idle almost all the time.
2. The emulator thread slept 1 ms after each 2 ms slice even at max speed or while behind, losing a
   third of the throughput.
3. With a circuit, `Live::after_chunk` cloned the LED id String for every chunk.

## What changed

- `Peripheral::cycles_until_event(irq, pins)` (default 0 = tick after every instruction): a lower
  bound on how many cycles can pass before the peripheral raises or clears an interrupt, changes a
  pin, or sets a flag. `Mcu::run_cycles` accumulates executed cycles and ticks all peripherals once
  per window, flushing (so the result is exact) before any peripheral register access, before an
  interrupt is acknowledged, when the earliest deadline is reached, and on return. `Mcu::step`
  is unchanged (ticks after every instruction) and is the reference.
- Implemented for Timer8/Timer16 (distance to the next compare/TOP/overflow, from the existing
  `skippable`/`plain_ticks`; Timer16 input capture only when its filter has settled), USART, GPIO,
  SPI, TWI (same idle conditions as their existing fast paths) and ADC (idle prescaler phase is
  advanced arithmetically). Peripherals that do not implement it keep per-instruction ticks.
- Engine: sleep only when caught up and below max speed; no String clone per LED per chunk.

## Equivalence

`core/tests/mcu_batching.rs` runs Uno and Mega programs (blink, serial with RX injection, PWM and
millis, ADC with changing inputs) twice, once with `Mcu::step` and once with `Mcu::run_cycles`, in
chunks of 1 to 20000 cycles, and compares after every chunk: cycles, PC, SP, SREG, registers,
peripheral registers (TCNT, TIFR, PIN, UCSR0A, ADC), pin events, pin levels and serial frames with
their cycle stamps. All existing tests (including the avr8js oracle suite) pass unchanged.

## Remaining headroom

The CPU loop alone is about 110-130 Mcycles/s (decode cache, `Cpu::step` with its per-step
interrupt poll through the bus, register/SREG access through `Vec<u8>`). Reaching 10x real time
(160) would need that loop restructured; not attempted here.
