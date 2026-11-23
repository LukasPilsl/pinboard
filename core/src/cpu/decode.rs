//! Opcode decoder: pure function, no CPU state. Covers the full AVR instruction set
//! (including ATmega2560-only EIJMP/EICALL/ELPM and 32-bit LDS/STS/JMP/CALL).

/// Index register pair for indirect addressing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ptr {
    X,
    Y,
    Z,
}

/// Addressing mode of LD/ST.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PtrMode {
    Plain,
    PostInc,
    PreDec,
}

/// A decoded instruction. Register fields are register numbers (0..=31),
/// `k` fields are immediates/offsets, `a` is an I/O address (0..=63 or 0..=31),
/// `b`/`s` are bit numbers. Branch/jump offsets are signed word offsets
/// (relative to PC+1); `Jmp`/`Call` carry absolute word addresses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Instruction {
    // arithmetic
    Add {
        d: u8,
        r: u8,
    },
    Adc {
        d: u8,
        r: u8,
    },
    Adiw {
        d: u8,
        k: u8,
    },
    Sub {
        d: u8,
        r: u8,
    },
    Subi {
        d: u8,
        k: u8,
    },
    Sbc {
        d: u8,
        r: u8,
    },
    Sbci {
        d: u8,
        k: u8,
    },
    Sbiw {
        d: u8,
        k: u8,
    },
    Inc {
        d: u8,
    },
    Dec {
        d: u8,
    },
    Neg {
        d: u8,
    },
    Mul {
        d: u8,
        r: u8,
    },
    Muls {
        d: u8,
        r: u8,
    },
    Mulsu {
        d: u8,
        r: u8,
    },
    Fmul {
        d: u8,
        r: u8,
    },
    Fmuls {
        d: u8,
        r: u8,
    },
    Fmulsu {
        d: u8,
        r: u8,
    },
    Cp {
        d: u8,
        r: u8,
    },
    Cpc {
        d: u8,
        r: u8,
    },
    Cpi {
        d: u8,
        k: u8,
    },
    // logic / shifts
    And {
        d: u8,
        r: u8,
    },
    Andi {
        d: u8,
        k: u8,
    },
    Or {
        d: u8,
        r: u8,
    },
    Ori {
        d: u8,
        k: u8,
    },
    Eor {
        d: u8,
        r: u8,
    },
    Com {
        d: u8,
    },
    Lsr {
        d: u8,
    },
    Asr {
        d: u8,
    },
    Ror {
        d: u8,
    },
    Swap {
        d: u8,
    },
    // branch
    Rjmp {
        k: i16,
    },
    Rcall {
        k: i16,
    },
    Jmp {
        k: u32,
    },
    Call {
        k: u32,
    },
    Ijmp,
    Icall,
    Eijmp,
    Eicall,
    Ret,
    Reti,
    Cpse {
        d: u8,
        r: u8,
    },
    Sbrc {
        r: u8,
        b: u8,
    },
    Sbrs {
        r: u8,
        b: u8,
    },
    Sbic {
        a: u8,
        b: u8,
    },
    Sbis {
        a: u8,
        b: u8,
    },
    Brbs {
        s: u8,
        k: i16,
    },
    Brbc {
        s: u8,
        k: i16,
    },
    // load / store / move
    Mov {
        d: u8,
        r: u8,
    },
    Movw {
        d: u8,
        r: u8,
    },
    Ldi {
        d: u8,
        k: u8,
    },
    Lds {
        d: u8,
        k: u16,
    },
    Sts {
        k: u16,
        r: u8,
    },
    Ld {
        d: u8,
        ptr: Ptr,
        mode: PtrMode,
    },
    St {
        r: u8,
        ptr: Ptr,
        mode: PtrMode,
    },
    /// LDD Rd, Y/Z+q (q = 0 is equivalent to plain LD).
    Ldd {
        d: u8,
        ptr: Ptr,
        q: u8,
    },
    Std {
        r: u8,
        ptr: Ptr,
        q: u8,
    },
    /// LPM (implicit form is d = 0, inc = false).
    Lpm {
        d: u8,
        inc: bool,
    },
    Elpm {
        d: u8,
        inc: bool,
    },
    /// SPM (inc = true is SPM Z+).
    Spm {
        inc: bool,
    },
    In {
        d: u8,
        a: u8,
    },
    Out {
        a: u8,
        r: u8,
    },
    Push {
        r: u8,
    },
    Pop {
        d: u8,
    },
    Xch {
        d: u8,
    },
    Las {
        d: u8,
    },
    Lac {
        d: u8,
    },
    Lat {
        d: u8,
    },
    // bit
    Sbi {
        a: u8,
        b: u8,
    },
    Cbi {
        a: u8,
        b: u8,
    },
    Bst {
        d: u8,
        b: u8,
    },
    Bld {
        d: u8,
        b: u8,
    },
    Bset {
        s: u8,
    },
    Bclr {
        s: u8,
    },
    // MCU control
    Nop,
    Sleep,
    Wdr,
    Break,
    Des {
        k: u8,
    },
    /// Unknown or reserved opcode.
    Illegal,
}

/// Executor group an instruction belongs to (one file per group in `cpu/exec`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Group {
    Arith,
    Logic,
    Branch,
    LoadStore,
    Bit,
    McuControl,
}

impl Instruction {
    /// Length in 16-bit words.
    pub fn words(&self) -> u32 {
        match self {
            Instruction::Lds { .. }
            | Instruction::Sts { .. }
            | Instruction::Jmp { .. }
            | Instruction::Call { .. } => 2,
            _ => 1,
        }
    }

    /// Mnemonic, upper case (derived from the variant name).
    pub fn name(&self) -> String {
        let s = format!("{self:?}");
        let end = s.find([' ', '{']).unwrap_or(s.len());
        s[..end].to_uppercase()
    }

    pub fn group(&self) -> Group {
        use Instruction::*;
        match self {
            Add { .. }
            | Adc { .. }
            | Adiw { .. }
            | Sub { .. }
            | Subi { .. }
            | Sbc { .. }
            | Sbci { .. }
            | Sbiw { .. }
            | Inc { .. }
            | Dec { .. }
            | Neg { .. }
            | Mul { .. }
            | Muls { .. }
            | Mulsu { .. }
            | Fmul { .. }
            | Fmuls { .. }
            | Fmulsu { .. }
            | Cp { .. }
            | Cpc { .. }
            | Cpi { .. } => Group::Arith,
            And { .. }
            | Andi { .. }
            | Or { .. }
            | Ori { .. }
            | Eor { .. }
            | Com { .. }
            | Lsr { .. }
            | Asr { .. }
            | Ror { .. }
            | Swap { .. } => Group::Logic,
            Rjmp { .. }
            | Rcall { .. }
            | Jmp { .. }
            | Call { .. }
            | Ijmp
            | Icall
            | Eijmp
            | Eicall
            | Ret
            | Reti
            | Cpse { .. }
            | Sbrc { .. }
            | Sbrs { .. }
            | Sbic { .. }
            | Sbis { .. }
            | Brbs { .. }
            | Brbc { .. } => Group::Branch,
            Mov { .. }
            | Movw { .. }
            | Ldi { .. }
            | Lds { .. }
            | Sts { .. }
            | Ld { .. }
            | St { .. }
            | Ldd { .. }
            | Std { .. }
            | Lpm { .. }
            | Elpm { .. }
            | Spm { .. }
            | In { .. }
            | Out { .. }
            | Push { .. }
            | Pop { .. }
            | Xch { .. }
            | Las { .. }
            | Lac { .. }
            | Lat { .. } => Group::LoadStore,
            Sbi { .. } | Cbi { .. } | Bst { .. } | Bld { .. } | Bset { .. } | Bclr { .. } => {
                Group::Bit
            }
            Nop | Sleep | Wdr | Break | Des { .. } | Illegal => Group::McuControl,
        }
    }
}

fn sext(v: u16, bits: u32) -> i16 {
    let shift = 16 - bits;
    ((v << shift) as i16) >> shift
}

/// Decode `op`; `next` is the following flash word (used by 32-bit instructions).
pub fn decode(op: u16, next: u16) -> Instruction {
    use Instruction::*;
    let d5 = ((op >> 4) & 0x1F) as u8;
    let r5 = ((op & 0x0F) | ((op >> 5) & 0x10)) as u8;
    let d4 = 16 + ((op >> 4) & 0x0F) as u8;
    let k8 = (((op >> 4) & 0xF0) | (op & 0x0F)) as u8;
    match op >> 12 {
        0x0 => match (op >> 8) & 0xF {
            0 => {
                if op == 0 {
                    Nop
                } else {
                    Illegal
                }
            }
            1 => Movw {
                d: (((op >> 4) & 0xF) * 2) as u8,
                r: ((op & 0xF) * 2) as u8,
            },
            2 => Muls {
                d: d4,
                r: 16 + (op & 0xF) as u8,
            },
            3 => {
                let d = 16 + ((op >> 4) & 7) as u8;
                let r = 16 + (op & 7) as u8;
                match ((op >> 7) & 1, (op >> 3) & 1) {
                    (0, 0) => Mulsu { d, r },
                    (0, 1) => Fmul { d, r },
                    (1, 0) => Fmuls { d, r },
                    _ => Fmulsu { d, r },
                }
            }
            4..=7 => Cpc { d: d5, r: r5 },
            8..=11 => Sbc { d: d5, r: r5 },
            _ => Add { d: d5, r: r5 },
        },
        0x1 => match (op >> 10) & 3 {
            0 => Cpse { d: d5, r: r5 },
            1 => Cp { d: d5, r: r5 },
            2 => Sub { d: d5, r: r5 },
            _ => Adc { d: d5, r: r5 },
        },
        0x2 => match (op >> 10) & 3 {
            0 => And { d: d5, r: r5 },
            1 => Eor { d: d5, r: r5 },
            2 => Or { d: d5, r: r5 },
            _ => Mov { d: d5, r: r5 },
        },
        0x3 => Cpi { d: d4, k: k8 },
        0x4 => Sbci { d: d4, k: k8 },
        0x5 => Subi { d: d4, k: k8 },
        0x6 => Ori { d: d4, k: k8 },
        0x7 => Andi { d: d4, k: k8 },
        0x8 | 0xA => {
            let q = (((op >> 8) & 0x20) | ((op >> 7) & 0x18) | (op & 7)) as u8;
            let ptr = if op & 8 != 0 { Ptr::Y } else { Ptr::Z };
            if op & 0x200 == 0 {
                Ldd { d: d5, ptr, q }
            } else {
                Std { r: d5, ptr, q }
            }
        }
        0x9 => decode_9(op, next, d5, r5),
        0xB => {
            let a = (((op >> 5) & 0x30) | (op & 0xF)) as u8;
            if op & 0x800 == 0 {
                In { d: d5, a }
            } else {
                Out { a, r: d5 }
            }
        }
        0xC => Rjmp {
            k: sext(op & 0xFFF, 12),
        },
        0xD => Rcall {
            k: sext(op & 0xFFF, 12),
        },
        0xE => Ldi { d: d4, k: k8 },
        _ => {
            // 0xF
            let b = (op & 7) as u8;
            match (op >> 9) & 7 {
                0 | 1 => Brbs {
                    s: b,
                    k: sext((op >> 3) & 0x7F, 7),
                },
                2 | 3 => Brbc {
                    s: b,
                    k: sext((op >> 3) & 0x7F, 7),
                },
                4 if op & 8 == 0 => Bld { d: d5, b },
                5 if op & 8 == 0 => Bst { d: d5, b },
                6 if op & 8 == 0 => Sbrc { r: d5, b },
                7 if op & 8 == 0 => Sbrs { r: d5, b },
                _ => Illegal,
            }
        }
    }
}

fn decode_9(op: u16, next: u16, d: u8, r: u8) -> Instruction {
    use Instruction::*;
    let hi = (op >> 8) & 0xF;
    let low = op & 0xF;
    let ptr_mode = |l: u16| match l {
        0x1 | 0x9 | 0xD => Some(PtrMode::PostInc),
        0x2 | 0xA | 0xE => Some(PtrMode::PreDec),
        0xC => Some(PtrMode::Plain),
        _ => None,
    };
    let ptr_of = |l: u16| match l {
        0x1 | 0x2 => Ptr::Z,
        0x9 | 0xA => Ptr::Y,
        _ => Ptr::X,
    };
    match hi {
        0 | 1 => match low {
            0 => Lds { d, k: next },
            4 => Lpm { d, inc: false },
            5 => Lpm { d, inc: true },
            6 => Elpm { d, inc: false },
            7 => Elpm { d, inc: true },
            0xF => Pop { d },
            l => match ptr_mode(l) {
                Some(mode) => Ld {
                    d,
                    ptr: ptr_of(l),
                    mode,
                },
                None => Illegal,
            },
        },
        2 | 3 => match low {
            0 => Sts { k: next, r: d },
            4 => Xch { d },
            5 => Las { d },
            6 => Lac { d },
            7 => Lat { d },
            0xF => Push { r: d },
            l => match ptr_mode(l) {
                Some(mode) => St {
                    r: d,
                    ptr: ptr_of(l),
                    mode,
                },
                None => Illegal,
            },
        },
        4 | 5 => match low {
            0 => Com { d },
            1 => Neg { d },
            2 => Swap { d },
            3 => Inc { d },
            5 => Asr { d },
            6 => Lsr { d },
            7 => Ror { d },
            0xA => Dec { d },
            8 => match op {
                0x9508 => Ret,
                0x9518 => Reti,
                0x9588 => Sleep,
                0x9598 => Break,
                0x95A8 => Wdr,
                0x95C8 => Lpm { d: 0, inc: false },
                0x95D8 => Elpm { d: 0, inc: false },
                0x95E8 => Spm { inc: false },
                0x95F8 => Spm { inc: true },
                _ if op & 0xFF8F == 0x9408 => Bset {
                    s: ((op >> 4) & 7) as u8,
                },
                _ if op & 0xFF8F == 0x9488 => Bclr {
                    s: ((op >> 4) & 7) as u8,
                },
                _ => Illegal,
            },
            9 => match op {
                0x9409 => Ijmp,
                0x9419 => Eijmp,
                0x9509 => Icall,
                0x9519 => Eicall,
                _ => Illegal,
            },
            0xB if hi == 4 => Des {
                k: ((op >> 4) & 0xF) as u8,
            },
            0xC..=0xF => {
                let hi6 = ((((op >> 4) & 0x1F) << 1) | (op & 1)) as u32;
                let k = (hi6 << 16) | next as u32;
                if low < 0xE {
                    Jmp { k }
                } else {
                    Call { k }
                }
            }
            _ => Illegal,
        },
        6 | 7 => {
            let dd = 24 + (((op >> 4) & 3) * 2) as u8;
            let k = (((op >> 2) & 0x30) | (op & 0xF)) as u8;
            if hi == 6 {
                Adiw { d: dd, k }
            } else {
                Sbiw { d: dd, k }
            }
        }
        8..=0xB => {
            let a = ((op >> 3) & 0x1F) as u8;
            let b = (op & 7) as u8;
            match hi {
                8 => Cbi { a, b },
                9 => Sbic { a, b },
                0xA => Sbi { a, b },
                _ => Sbis { a, b },
            }
        }
        _ => Mul { d, r },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Instruction::*;

    fn d(op: u16) -> Instruction {
        decode(op, 0x1234)
    }

    #[test]
    fn decode_table() {
        let cases: &[(u16, Instruction)] = &[
            (0x0000, Nop),
            (0x0123, Movw { d: 4, r: 6 }),
            (0x0212, Muls { d: 17, r: 18 }),
            (0x0312, Mulsu { d: 17, r: 18 }),
            (0x031A, Fmul { d: 17, r: 18 }),
            (0x0392, Fmuls { d: 17, r: 18 }),
            (0x039A, Fmulsu { d: 17, r: 18 }),
            (0x0412, Cpc { d: 1, r: 2 }),
            (0x0812, Sbc { d: 1, r: 2 }),
            (0x0C12, Add { d: 1, r: 2 }),
            (0x2FF0, Mov { d: 31, r: 16 }),
            (0x1012, Cpse { d: 1, r: 2 }),
            (0x1412, Cp { d: 1, r: 2 }),
            (0x1812, Sub { d: 1, r: 2 }),
            (0x1C12, Adc { d: 1, r: 2 }),
            (0x2012, And { d: 1, r: 2 }),
            (0x2412, Eor { d: 1, r: 2 }),
            (0x2812, Or { d: 1, r: 2 }),
            (0x3A5F, Cpi { d: 21, k: 0xAF }),
            (0x4012, Sbci { d: 17, k: 0x02 }),
            (0x5012, Subi { d: 17, k: 0x02 }),
            (0x6012, Ori { d: 17, k: 0x02 }),
            (0x7012, Andi { d: 17, k: 0x02 }),
            (
                0x8000,
                Ldd {
                    d: 0,
                    ptr: Ptr::Z,
                    q: 0,
                },
            ),
            (
                0x8008,
                Ldd {
                    d: 0,
                    ptr: Ptr::Y,
                    q: 0,
                },
            ),
            (
                0xAC0F,
                Ldd {
                    d: 0,
                    ptr: Ptr::Y,
                    q: 0x3F,
                },
            ),
            (
                0x8208,
                Std {
                    r: 0,
                    ptr: Ptr::Y,
                    q: 0,
                },
            ),
            (0x9000, Lds { d: 0, k: 0x1234 }),
            (
                0x9011,
                Ld {
                    d: 1,
                    ptr: Ptr::Z,
                    mode: PtrMode::PostInc,
                },
            ),
            (
                0x9022,
                Ld {
                    d: 2,
                    ptr: Ptr::Z,
                    mode: PtrMode::PreDec,
                },
            ),
            (0x9014, Lpm { d: 1, inc: false }),
            (0x9015, Lpm { d: 1, inc: true }),
            (0x9016, Elpm { d: 1, inc: false }),
            (0x9017, Elpm { d: 1, inc: true }),
            (
                0x9019,
                Ld {
                    d: 1,
                    ptr: Ptr::Y,
                    mode: PtrMode::PostInc,
                },
            ),
            (
                0x901A,
                Ld {
                    d: 1,
                    ptr: Ptr::Y,
                    mode: PtrMode::PreDec,
                },
            ),
            (
                0x901C,
                Ld {
                    d: 1,
                    ptr: Ptr::X,
                    mode: PtrMode::Plain,
                },
            ),
            (
                0x901D,
                Ld {
                    d: 1,
                    ptr: Ptr::X,
                    mode: PtrMode::PostInc,
                },
            ),
            (
                0x901E,
                Ld {
                    d: 1,
                    ptr: Ptr::X,
                    mode: PtrMode::PreDec,
                },
            ),
            (0x901F, Pop { d: 1 }),
            (0x9210, Sts { k: 0x1234, r: 1 }),
            (
                0x9211,
                St {
                    r: 1,
                    ptr: Ptr::Z,
                    mode: PtrMode::PostInc,
                },
            ),
            (
                0x921C,
                St {
                    r: 1,
                    ptr: Ptr::X,
                    mode: PtrMode::Plain,
                },
            ),
            (0x9214, Xch { d: 1 }),
            (0x9215, Las { d: 1 }),
            (0x9216, Lac { d: 1 }),
            (0x9217, Lat { d: 1 }),
            (0x921F, Push { r: 1 }),
            (0x9400, Com { d: 0 }),
            (0x9411, Neg { d: 1 }),
            (0x9412, Swap { d: 1 }),
            (0x9413, Inc { d: 1 }),
            (0x9415, Asr { d: 1 }),
            (0x9416, Lsr { d: 1 }),
            (0x9417, Ror { d: 1 }),
            (0x941A, Dec { d: 1 }),
            (0x9408, Bset { s: 0 }),
            (0x9478, Bset { s: 7 }),
            (0x94F8, Bclr { s: 7 }),
            (0x9409, Ijmp),
            (0x9419, Eijmp),
            (0x9509, Icall),
            (0x9519, Eicall),
            (0x9508, Ret),
            (0x9518, Reti),
            (0x9588, Sleep),
            (0x9598, Break),
            (0x95A8, Wdr),
            (0x95C8, Lpm { d: 0, inc: false }),
            (0x95D8, Elpm { d: 0, inc: false }),
            (0x95E8, Spm { inc: false }),
            (0x95F8, Spm { inc: true }),
            (0x94FB, Des { k: 15 }),
            (0x940C, Jmp { k: 0x1234 }),
            (0x95FD, Jmp { k: 0x3F_1234 }),
            (0x940E, Call { k: 0x1234 }),
            (0x9656, Adiw { d: 26, k: 0x16 }),
            (0x9756, Sbiw { d: 26, k: 0x16 }),
            (0x9AC1, Sbi { a: 24, b: 1 }),
            (0x98C1, Cbi { a: 24, b: 1 }),
            (0x99C1, Sbic { a: 24, b: 1 }),
            (0x9BC1, Sbis { a: 24, b: 1 }),
            (0x9C12, Mul { d: 1, r: 2 }),
            (0xB1E5, In { d: 30, a: 0x05 }),
            (0xB9E5, Out { a: 0x05, r: 30 }),
            (0xBFDF, Out { a: 0x3F, r: 29 }),
            (0xC000, Rjmp { k: 0 }),
            (0xCFFF, Rjmp { k: -1 }),
            (0xD7FF, Rcall { k: 2047 }),
            (0xE0A5, Ldi { d: 26, k: 0x05 }),
            (0xF409, Brbc { s: 1, k: 1 }),
            (0xF3F1, Brbs { s: 1, k: -2 }),
            (0xF812, Bld { d: 1, b: 2 }),
            (0xFA12, Bst { d: 1, b: 2 }),
            (0xFC12, Sbrc { r: 1, b: 2 }),
            (0xFE12, Sbrs { r: 1, b: 2 }),
            (0x01FF, Movw { d: 30, r: 30 }),
            (0x0001, Illegal),
            (0x9003, Illegal),
            (0xF808, Illegal),
        ];
        for (op, want) in cases {
            assert_eq!(d(*op), *want, "opcode {op:#06X}");
        }
    }

    #[test]
    fn words_and_names() {
        assert_eq!(d(0x9000).words(), 2);
        assert_eq!(d(0x9210).words(), 2);
        assert_eq!(d(0x940C).words(), 2);
        assert_eq!(d(0x940E).words(), 2);
        assert_eq!(d(0x0000).words(), 1);
        assert_eq!(d(0x9413).name(), "INC");
        assert_eq!(Instruction::Nop.name(), "NOP");
    }

    #[test]
    fn every_opcode_decodes() {
        for op in 0..=u16::MAX {
            let _ = decode(op, 0).words();
        }
    }
}
