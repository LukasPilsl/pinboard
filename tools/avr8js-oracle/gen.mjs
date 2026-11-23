#!/usr/bin/env node
// Golden-trace generator for core/tests/cpu_oracle.rs.
//
// Runs random single instructions through avr8js (the oracle, pinned in package.json)
// and writes one fixture per instruction family to core/tests/fixtures/oracle_<family>.json.
// The Rust test replays the fixtures on pinboard_core::cpu::Cpu; Node is NOT needed to run it.
//
// Determinism: every family has its own PRNG (mulberry32) seeded with
// BASE_SEED + family index. Output has no timestamps, so `node gen.mjs` twice gives
// byte-identical files. Do not change the generator without regenerating all fixtures.
//
// Usage: npm install && node gen.mjs

import { writeFileSync, mkdirSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { CPU, avrInstruction } from 'avr8js';

const HERE = dirname(fileURLToPath(import.meta.url));
const OUT_DIR = join(HERE, '..', '..', 'core', 'tests', 'fixtures');

const CASES_PER_FAMILY = 300;
const BASE_SEED = 0x5eed0000;
// ATmega328P geometry as seen by avr8js: 32 KiB flash (16384 words), data space 0x100 + 2 KiB SRAM.
const PROG_WORDS = 16384;
const SRAM_BYTES = 2048;
const DATA_LEN = 0x100 + SRAM_BYTES; // 0x900, same as our McuConfig::atmega328p().data_size
// Only program words 0..15 are generated; everything else in flash is 0x0000 (NOP) in both emulators.
const FLASH_WORDS = 16;
// Compared SRAM range (task spec: data addresses 0x200..0x7FF).
const SRAM_LO = 0x200;
const SRAM_HI = 0x800;
// Random SRAM window written before the instruction runs (only where the family needs memory).
const WIN_LEN = 32;

// ---------- PRNG (mulberry32) ----------
function makeRng(seed) {
  let a = seed >>> 0;
  const next = () => {
    a = (a + 0x6d2b79f5) >>> 0;
    let t = a;
    t = Math.imul(t ^ (t >>> 15), t | 1);
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
  return {
    int: (lo, hi) => lo + Math.floor(next() * (hi - lo + 1)),
    pick: (arr) => arr[Math.floor(next() * arr.length)],
  };
}

// ---------- encoders (AVR instruction set manual) ----------
const rrOp = (base, d, r) => base | ((r & 0x10) << 5) | (d << 4) | (r & 0xf);
const riOp = (base, d, k) => base | ((k & 0xf0) << 4) | ((d - 16) << 4) | (k & 0xf);
const dOp = (base, d) => base | (d << 4);

// ---------- instruction families ----------
// Each gen(R, st) mutates the initial state `st` as needed and returns { mn, words }.
// `words` is placed at flash word 0 (1..3 words). Unspecified flash is NOP.

function genArith(R) {
  const d = R.int(0, 31);
  const r = R.int(0, 31);
  const hi = R.int(16, 31);
  const k = R.int(0, 255);
  const mn = R.pick([
    'ADD', 'ADC', 'SUB', 'SBC', 'CP', 'CPC', 'MUL', 'MULS', 'MULSU',
    'FMUL', 'FMULS', 'FMULSU', 'SUBI', 'SBCI', 'CPI', 'ADIW', 'SBIW',
    'INC', 'DEC', 'NEG',
  ]);
  const lo8 = (x) => 16 + (x & 7); // 16..23
  switch (mn) {
    case 'ADD': return { mn, words: [rrOp(0x0c00, d, r)] };
    case 'ADC': return { mn, words: [rrOp(0x1c00, d, r)] };
    case 'SUB': return { mn, words: [rrOp(0x1800, d, r)] };
    case 'SBC': return { mn, words: [rrOp(0x0800, d, r)] };
    case 'CP': return { mn, words: [rrOp(0x1400, d, r)] };
    case 'CPC': return { mn, words: [rrOp(0x0400, d, r)] };
    case 'MUL': return { mn, words: [rrOp(0x9c00, d, r)] };
    case 'MULS': return { mn, words: [0x0200 | ((hi - 16) << 4) | (R.int(16, 31) - 16)] };
    case 'MULSU': return { mn, words: [0x0300 | ((lo8(d) - 16) << 4) | (lo8(r) - 16)] };
    case 'FMUL': return { mn, words: [0x0308 | ((lo8(d) - 16) << 4) | (lo8(r) - 16)] };
    case 'FMULS': return { mn, words: [0x0380 | ((lo8(d) - 16) << 4) | (lo8(r) - 16)] };
    case 'FMULSU': return { mn, words: [0x0388 | ((lo8(d) - 16) << 4) | (lo8(r) - 16)] };
    case 'SUBI': return { mn, words: [riOp(0x5000, hi, k)] };
    case 'SBCI': return { mn, words: [riOp(0x4000, hi, k)] };
    case 'CPI': return { mn, words: [riOp(0x3000, hi, k)] };
    case 'ADIW':
    case 'SBIW': {
      const pair = R.pick([24, 26, 28, 30]);
      const kk = R.int(0, 63);
      const base = mn === 'ADIW' ? 0x9600 : 0x9700;
      return { mn, words: [base | ((kk & 0x30) << 2) | (((pair - 24) >> 1) << 4) | (kk & 0xf)] };
    }
    case 'INC': return { mn, words: [dOp(0x9403, d)] };
    case 'DEC': return { mn, words: [dOp(0x940a, d)] };
    case 'NEG': return { mn, words: [dOp(0x9401, d)] };
  }
  throw new Error('unreachable');
}

function genLogic(R) {
  const d = R.int(0, 31);
  const r = R.int(0, 31);
  const hi = R.int(16, 31);
  const k = R.int(0, 255);
  const mn = R.pick(['AND', 'OR', 'EOR', 'ANDI', 'ORI', 'COM', 'LSR', 'ASR', 'ROR', 'SWAP']);
  switch (mn) {
    case 'AND': return { mn, words: [rrOp(0x2000, d, r)] };
    case 'OR': return { mn, words: [rrOp(0x2800, d, r)] };
    case 'EOR': return { mn, words: [rrOp(0x2400, d, r)] };
    case 'ANDI': return { mn, words: [riOp(0x7000, hi, k)] };
    case 'ORI': return { mn, words: [riOp(0x6000, hi, k)] };
    case 'COM': return { mn, words: [dOp(0x9400, d)] };
    case 'LSR': return { mn, words: [dOp(0x9406, d)] };
    case 'ASR': return { mn, words: [dOp(0x9405, d)] };
    case 'ROR': return { mn, words: [dOp(0x9407, d)] };
    case 'SWAP': return { mn, words: [dOp(0x9402, d)] };
  }
  throw new Error('unreachable');
}

function genBit(R) {
  const d = R.int(0, 31);
  const b = R.int(0, 7);
  const mn = R.pick(['BSET', 'BCLR', 'BST', 'BLD']);
  switch (mn) {
    case 'BSET': return { mn, words: [0x9408 | (b << 4)] };
    case 'BCLR': return { mn, words: [0x9488 | (b << 4)] };
    case 'BST': return { mn, words: [0xfa00 | (d << 4) | b] };
    case 'BLD': return { mn, words: [0xf800 | (d << 4) | b] };
  }
  throw new Error('unreachable');
}

// Skippable follower for CPSE/SBRC/SBRS: a 1-word or 2-word instruction, never executed
// when the skip is taken, executed otherwise.
function skipFollower(R, st) {
  const kind = R.pick(['add', 'lds', 'call']);
  if (kind === 'add') {
    return [rrOp(0x0c00, R.int(0, 31), R.int(0, 31))];
  }
  if (kind === 'lds') {
    return [dOp(0x9000, R.int(0, 31)), st.win ? st.win.base + R.int(0, WIN_LEN - 1) : 0x210];
  }
  return [0x940e, R.int(0, 15)];
}

function genBranch(R, st) {
  const mn = R.pick(['RJMP', 'BRBS', 'BRBC', 'IJMP', 'CPSE', 'SBRC', 'SBRS']);
  switch (mn) {
    case 'RJMP': return { mn, words: [0xc000 | (R.int(-2048, 2047) & 0xfff)] };
    case 'BRBS':
    case 'BRBC': {
      const base = mn === 'BRBS' ? 0xf000 : 0xf400;
      const k = R.int(-64, 63);
      return { mn, words: [base | ((k & 0x7f) << 3) | R.int(0, 7)] };
    }
    case 'IJMP': {
      st.regs[30] = R.int(0, 15);
      st.regs[31] = 0;
      return { mn, words: [0x9409] };
    }
    case 'CPSE': {
      const w = [rrOp(0x1000, R.int(0, 31), R.int(0, 31))];
      return { mn, words: w.concat(skipFollower(R, st)) };
    }
    case 'SBRC':
    case 'SBRS': {
      const base = mn === 'SBRC' ? 0xfc00 : 0xfe00;
      const w = [base | (R.int(0, 31) << 4) | R.int(0, 7)];
      return { mn, words: w.concat(skipFollower(R, st)) };
    }
  }
  throw new Error('unreachable');
}

const PTR = { X: 26, Y: 28, Z: 30 };

function genLoadStore(R, st) {
  const p = R.pick(['X', 'Y', 'Z']);
  const pb = PTR[p];
  const P = R.int(0x210, 0x6e0);
  st.regs[pb] = P & 0xff;
  st.regs[pb + 1] = P >> 8;
  st.win = { base: P - 8 };
  const kind = R.pick(['ld', 'st', 'ldd', 'std', 'lds', 'sts']);
  // LDD/STD only exist for Y and Z; X-based accesses use Y for those kinds.
  const pp = kind === 'ldd' || kind === 'std' ? (p === 'X' ? 'Y' : p) : p;
  const ppb = PTR[pp];
  // Rd/Rr must not overlap the pointer pair (result is undefined in the manual for post/pre modes).
  const reg = (() => {
    let x;
    do {
      x = R.int(0, 31);
    } while (x === ppb || x === ppb + 1);
    return x;
  })();
  // Mode tables: [plain/disp-0, post-increment, pre-decrement] opcodes without the register field.
  const LD = { X: [0x900c, 0x900d, 0x900e], Y: [0x8008, 0x9009, 0x900a], Z: [0x8000, 0x9001, 0x9002] };
  const ST = { X: [0x920c, 0x920d, 0x920e], Y: [0x8208, 0x9209, 0x920a], Z: [0x8200, 0x9201, 0x9202] };
  if (kind === 'ld') {
    const m = R.int(0, 2);
    return { mn: 'LD', words: [dOp(LD[p][m], reg)] };
  }
  if (kind === 'st') {
    const m = R.int(0, 2);
    return { mn: 'ST', words: [dOp(ST[p][m], reg)] };
  }
  if (kind === 'ldd' || kind === 'std') {
    st.regs[ppb] = P & 0xff;
    st.regs[ppb + 1] = P >> 8;
    const q = R.int(1, 63);
    const dispBits = ((q & 0x20) << 8) | ((q & 0x18) << 7) | (q & 7);
    const base = kind === 'ldd' ? (pp === 'Y' ? 0x8008 : 0x8000) : (pp === 'Y' ? 0x8208 : 0x8200);
    return { mn: kind === 'ldd' ? 'LDD' : 'STD', words: [base | dispBits | (reg << 4)] };
  }
  const addr = st.win.base + R.int(0, WIN_LEN - 1);
  if (kind === 'lds') return { mn: 'LDS', words: [dOp(0x9000, reg), addr] };
  return { mn: 'STS', words: [dOp(0x9200, reg), addr] };
}

function genLpm(R, st) {
  const z = R.int(0, 31);
  st.regs[30] = z;
  st.regs[31] = 0;
  // Words 1..15 are data for LPM to read (word 0 is the instruction itself).
  for (let i = 1; i < FLASH_WORDS; i++) st.flash[i] = R.int(0, 0xffff);
  const mode = R.pick(['R0', 'Z', 'Zinc']);
  if (mode === 'R0') return { mn: 'LPM', words: [0x95c8] };
  const d = R.int(0, 29); // avoid Rd overlapping Z (undefined per manual when Z+)
  if (mode === 'Z') return { mn: 'LPM', words: [dOp(0x9004, d)] };
  return { mn: 'LPM', words: [dOp(0x9005, d)] };
}

function genMovw(R) {
  return { mn: 'MOVW', words: [0x0100 | ((R.int(0, 15)) << 4) | R.int(0, 15)] };
}

function genPushPop(R, st) {
  const sp = st.sp;
  st.win = { base: sp - 8 };
  if (R.pick([true, false])) {
    return { mn: 'PUSH', words: [dOp(0x920f, R.int(0, 31))] };
  }
  return { mn: 'POP', words: [dOp(0x900f, R.int(0, 31))] };
}

function genCallRet(R, st) {
  const sp = st.sp;
  st.win = { base: sp - 8 };
  const mn = R.pick(['CALL', 'RCALL', 'ICALL', 'RET', 'RETI']);
  switch (mn) {
    case 'CALL': return { mn, words: [0x940e, R.int(0, 15)] };
    case 'RCALL': return { mn, words: [0xd000 | (R.int(-16, 15) & 0xfff)] };
    case 'ICALL': {
      st.regs[30] = R.int(0, 15);
      st.regs[31] = 0;
      return { mn, words: [0x9509] };
    }
    case 'RET': st.ret = true; return { mn, words: [0x9508] };
    case 'RETI': st.ret = true; return { mn, words: [0x9518] };
  }
  throw new Error('unreachable');
}

const FAMILIES = [
  { name: 'arith', gen: genArith },
  { name: 'logic', gen: genLogic },
  { name: 'bit', gen: genBit },
  { name: 'branch', gen: genBranch },
  { name: 'loadstore', gen: genLoadStore },
  { name: 'lpm', gen: genLpm },
  { name: 'movw', gen: genMovw },
  { name: 'pushpop', gen: genPushPop },
  { name: 'callret', gen: genCallRet },
];

// ---------- case construction and oracle run ----------
const hexBytes = (arr) => arr.map((b) => b.toString(16).padStart(2, '0')).join('');
const hexWords = (arr) => arr.map((w) => w.toString(16).padStart(4, '0')).join('');

function makeCase(R, fam) {
  const st = {
    regs: Array.from({ length: 32 }, () => R.int(0, 255)),
    sreg: R.int(0, 255),
    sp: R.int(0x300, 0x7f0),
    flash: new Array(FLASH_WORDS).fill(0),
    win: null,
    ret: false,
  };
  const ins = fam.gen(R, st);
  ins.words.forEach((w, i) => {
    st.flash[i] = w;
  });
  if (st.win) {
    st.win.bytes = Array.from({ length: WIN_LEN }, () => R.int(0, 255));
    if (st.ret) {
      // Return address (2 bytes, pc_bytes = 2) must land in 0..3855 so both emulators stay in flash.
      st.win.bytes[(st.sp + 1) - st.win.base] = R.int(0, 15);
      st.win.bytes[(st.sp + 2) - st.win.base] = R.int(0, 15);
    }
  }

  // Oracle run: exactly one instruction (every family completes in one step).
  const prog = new Uint16Array(PROG_WORDS);
  st.flash.forEach((w, i) => {
    prog[i] = w;
  });
  const cpu = new CPU(prog, SRAM_BYTES);
  cpu.reset();
  for (let r = 0; r < 32; r++) cpu.data[r] = st.regs[r];
  cpu.data[95] = st.sreg;
  cpu.SP = st.sp;
  cpu.pc = 0;
  cpu.cycles = 0;
  if (st.win) {
    for (let i = 0; i < WIN_LEN; i++) cpu.data[st.win.base + i] = st.win.bytes[i];
  }
  const before = cpu.data.slice(SRAM_LO, SRAM_HI);
  avrInstruction(cpu);

  const changed = [];
  for (let a = SRAM_LO; a < SRAM_HI; a++) {
    if (cpu.data[a] !== before[a - SRAM_LO]) changed.push([a, cpu.data[a]]);
  }

  const opcode = st.flash[0];
  return {
    op: opcode.toString(16).padStart(4, '0'),
    mn: ins.mn,
    init: {
      flash: hexWords(st.flash),
      regs: hexBytes(st.regs),
      sreg: st.sreg,
      sp: st.sp,
      win: st.win ? { base: st.win.base, hex: hexBytes(st.win.bytes) } : null,
    },
    expect: {
      regs: hexBytes(Array.from(cpu.data.subarray(0, 32))),
      sreg: cpu.data[95],
      sp: cpu.SP,
      // avr8js wraps PC with JS `%`, which keeps the sign (a backward jump below word 0 gives a
      // negative PC). Hardware wraps modulo flash size, so normalize to 0..PROG_WORDS-1.
      pc: ((cpu.pc % PROG_WORDS) + PROG_WORDS) % PROG_WORDS,
      cycles: cpu.cycles,
      sram: changed,
    },
  };
}

function writeFixture(famName, seedIdx, cases) {
  const file = join(OUT_DIR, `oracle_${famName}.json`);
  const header = {
    oracle: 'avr8js@0.21.1',
    generator: 'tools/avr8js-oracle/gen.mjs',
    family: famName,
    seed: BASE_SEED + seedIdx,
    cases: cases.length,
  };
  // One case per line keeps diffs readable and the file git-friendly.
  const body = cases.map((c) => '    ' + JSON.stringify(c)).join(',\n');
  const text = `{\n  "oracle": ${JSON.stringify(header.oracle)},\n  "generator": ${JSON.stringify(header.generator)},\n  "family": ${JSON.stringify(header.family)},\n  "seed": ${header.seed},\n  "cases": [\n${body}\n  ]\n}\n`;
  writeFileSync(file, text);
  return file;
}

mkdirSync(OUT_DIR, { recursive: true });
FAMILIES.forEach((fam, idx) => {
  const seed = BASE_SEED + idx;
  const R = makeRng(seed);
  const cases = [];
  for (let i = 0; i < CASES_PER_FAMILY; i++) {
    cases.push(makeCase(R, fam));
  }
  const file = writeFixture(fam.name, idx, cases);
  console.log(`${fam.name}: ${cases.length} cases -> ${file}`);
});
