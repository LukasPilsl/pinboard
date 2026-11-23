# avr8js oracle

Golden traces for the CPU differential test `core/tests/cpu_oracle.rs`.

`gen.mjs` runs random single instructions through [avr8js](https://github.com/wokwi/avr8js)
(MIT) and writes the results to `core/tests/fixtures/oracle_<family>.json`. The Rust test
replays the fixtures on our CPU (ATmega328P config). **Node is only needed to regenerate
fixtures; `cargo test` never runs Node.**

## Pinned oracle

- avr8js **0.21.1** (exact, see `package.json`; matches `reference/emulators/avr8js`).
- Dependencies are installed only inside this directory (`node_modules/` is git-ignored).

## Regenerate

```sh
cd tools/avr8js-oracle
npm ci            # or: npm install (first time; commit package-lock.json changes)
node gen.mjs      # or: npm run gen
cargo test -p pinboard-core --test cpu_oracle   # from the repo root
```

The generator is deterministic: each family uses a mulberry32 PRNG seeded with
`0x5eed0000 + family index` (families in the order of `FAMILIES` in `gen.mjs`), and the
output has no timestamps. Running it twice gives byte-identical files. If you change the
generator, regenerate all fixtures and commit them together.

## What is generated

- 9 families x 300 cases: `arith` (ADD..NEG, MUL family, ADIW/SBIW), `logic`, `bit`
  (BSET/BCLR/BST/BLD), `branch` (RJMP, BRBS/BRBC, IJMP, CPSE/SBRC/SBRS with a skipped
  1- or 2-word follower), `loadstore` (LD/ST/LDD/STD/LDS/STS, SRAM only), `lpm`
  (LPM, LPM Rd,Z, LPM Rd,Z+), `movw`, `pushpop`, `callret` (CALL, RCALL, ICALL, RET, RETI).
- Each case: initial r0..r31, SREG, SP, a 16-word flash image (program at word 0, NOPs or
  LPM data after it), and an optional 32-byte SRAM window; the expected r0..r31, SREG, SP,
  PC, cycles and changed SRAM bytes (0x200..0x7FF) after exactly one instruction.
- Out of scope: XMEGA, MCU peripheral I/O (SBI/CBI/SBIC/SBIS, IN/OUT), SPM, WDR, SLEEP.

## Oracle normalization and known avr8js bugs

- **PC normalization (generator):** avr8js wraps PC with JS `%`, which keeps the sign.
  A backward jump below word 0 gives a negative PC. The generator maps it to
  `PC mod 16384`, which is what hardware does. No CPU behavior is masked.
- **Known avr8js bugs (masked in the test, with a check):** `KNOWN_DIFFS` in
  `cpu_oracle.rs` lists them by mnemonic and field. avr8js computes H from bit 0 of the
  carry/borrow expression instead of bit 3 (ADD, ADC, SUB, SUBI, SBC, SBCI, CP, CPC, CPI,
  NEG), writes a borrow-style H for SBIW (the manual says H is unaffected), and sets FMULSU
  Z when the result is nonzero. A listed field is accepted only if our value equals the
  AVR-manual formula computed in the test from the case's initial state.
  Anything else fails the test.
