# CPU architecture (crate `pinboard-core`, module `cpu`)

License: MIT OR Apache-2.0. No GUI deps, no unsafe.

## Layout

```
core/src/hex.rs            Intel HEX -> flat byte image (00,01,02,04; checksum verified)
core/src/cpu/mod.rs        Cpu, McuConfig, IoBus, CpuError, step()
core/src/cpu/decode.rs     decode(opcode, next) -> Instruction (ALL AVR instructions)
core/src/cpu/exec/mod.rs   routes Instruction::group() to a group file; todo_instr()
core/src/cpu/exec/{arith,logic,branch,load_store,bit,mcu_control}.rs
core/tests/cpu_*.rs        integration tests (instructions, blink on Uno and Mega)
```

## Model

- `Cpu::new(&Board)` picks `McuConfig` by `board.mcu` and sizes flash/data from `board.memory`.
  `Cpu::from_config` skips the board. Data space: regs 0x00-0x1F, I/O 0x20-0x5F, ext I/O to
  `ext_io_end` (328P 0xFF, 2560 0x1FF), SRAM after (328P 0x900 total, 2560 0x2200).
- PC is in words (`pc_bytes` 2 or 3 sets return-address size and CALL/RET cycles).
- SREG/SP/RAMPZ/EIND live in `cpu.data` (0x5F, 0x5D/0x5E, 0x5B, 0x5C); use `flag()`, `sp()`.
- `step()`: optional interrupt, fetch, `decode`, advance PC, `exec::execute`, add cycles. On error
  PC is restored. `Instruction::Illegal` -> `CpuError::Illegal`.
- Cycle counts follow the AVR Instruction Set Manual for the ATmega (non-XMEGA) column.
- `reset()` sets SP = RAMEND for convenience (hardware leaves it 0; firmware sets it anyway).

## Peripheral hook (Phase 2)

`trait IoBus` (default = plain RAM): `read(addr, stored)`, `write(addr, value, stored)` for
data addresses `0x20..=ext_io_end`, and `pending_interrupt()` polled at the instruction
boundary when SREG.I is set (returns vector number; vector n starts at word `n * vector_words`).
Attach with `cpu.set_io_bus(Box::new(...))`. Interrupt entry takes 4 cycles (2-byte PC) or 5 (3-byte PC); one instruction runs after SEI/RETI before the next interrupt is taken (`irq_delay`). Peripherals: see `docs/peripherals.md`.

## Adding an instruction group member

1. Open only the group file (`Instruction::group()` in decode.rs lists membership).
2. Add `fn name(cpu, ...) -> ExecResult` returning the cycle count, and a match arm in that
   file's `execute`. Unlisted instructions fall through to `todo_instr`
   (`CpuError::Unimplemented(name)`). On entry `cpu.pc` already points past the instruction
   (2 words for LDS/STS/JMP/CALL).
3. Use `cpu.read_data/write_data` (not `cpu.data`) for I/O and SRAM so the bus sees accesses.
4. Add tests in `core/tests/cpu_<group>.rs`: result, every flag, cycles, edge values
   (0x00, 0x7F, 0x80, 0xFF). Remove the instruction from "not implemented" comments.

## Testing against avr8js

Oracle (read-only, never copy code): `reference/emulators/avr8js/src/cpu/instruction.ts` and
`instruction.spec.ts`. For each instruction, find its spec cases and port the opcode, initial
registers/SREG and expected registers/SREG/cycles into a Rust test. Cross-check with the
manual (`reference/datasheets/avr-instruction-set-manual.txt`) where avr8js is ATmega328P
specific (e.g. 16-bit PC timing); the Mega config has 3-byte PC and +1 cycle on CALL/RET.

## Status

Implemented: NOP, LDI, MOV, OUT, IN, RJMP, ADD, SUBI, CPI, INC, DEC, BRBS/BRBC (BRNE),
SBI, CBI, PUSH, POP, RCALL, RET. Everything else decodes and returns `Unimplemented`.
