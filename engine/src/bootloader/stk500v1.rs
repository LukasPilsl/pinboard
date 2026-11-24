//! STK500v1 as spoken by optiboot (avrdude `-carduino`). Byte-at-a-time state machine.
use super::{FlashBuf, Geometry, Reply};

const INSYNC: u8 = 0x14;
const OK: u8 = 0x10;
const NOSYNC: u8 = 0x15;
const EOP: u8 = 0x20;

pub struct Responder {
    geo: Geometry,
    flash: FlashBuf,
    /// Word address.
    addr: usize,
    buf: Vec<u8>,
}

impl Responder {
    pub fn new(geo: Geometry) -> Self {
        Responder {
            geo,
            flash: FlashBuf::new(geo.flash_bytes),
            addr: 0,
            buf: Vec::new(),
        }
    }

    /// Total bytes of the command in `buf` (opcode and EOP included), once known.
    fn need(&self) -> Option<usize> {
        let op = *self.buf.first()?;
        Some(match op {
            0x30 | 0x50 | 0x51 | 0x75 => 2,
            0x41 => 3,
            0x42 => 22,
            // SET_DEVICE_EXT: byte 1 is the length of the parameter block including itself.
            0x45 => {
                if self.buf.len() < 2 {
                    return None;
                }
                2 + self.buf[1] as usize
            }
            0x55 => 4,
            0x56 => 6,
            0x74 => 5,
            0x64 => {
                if self.buf.len() < 3 {
                    return None;
                }
                let n = ((self.buf[1] as usize) << 8) | self.buf[2] as usize;
                4 + n + 1
            }
            _ => {
                // Unknown: swallow until EOP.
                return (self.buf.last() == Some(&EOP)).then_some(self.buf.len());
            }
        })
    }

    pub fn feed(&mut self, b: u8, r: &mut Reply) {
        if self.buf.is_empty() && b == EOP {
            return; // stray terminator
        }
        self.buf.push(b);
        let Some(need) = self.need() else { return };
        if self.buf.len() < need {
            return;
        }
        let cmd = std::mem::take(&mut self.buf);
        self.run(&cmd, r);
    }

    fn run(&mut self, c: &[u8], r: &mut Reply) {
        if c.last() != Some(&EOP) {
            r.out.push(NOSYNC);
            return;
        }
        r.out.push(INSYNC);
        match c[0] {
            0x41 => r.out.push(match c[1] {
                0x80 => 0x02,
                0x81 => 0x06,
                0x82 => 0x04,
                _ => 0x03, // unknown parameter, like optiboot
            }),
            0x55 => self.addr = (c[1] as usize) | ((c[2] as usize) << 8),
            0x64 => {
                let n = ((c[1] as usize) << 8) | c[2] as usize;
                if c[3] == b'F' {
                    self.flash.write(self.addr * 2, &c[4..4 + n]);
                    self.addr += n / 2;
                }
            }
            0x74 => {
                let n = ((c[1] as usize) << 8) | c[2] as usize;
                if c[3] == b'F' {
                    r.out.extend(self.flash.read(self.addr * 2, n));
                    self.addr += n / 2;
                } else {
                    r.out.extend(std::iter::repeat_n(0xFF, n));
                }
            }
            0x75 => r.out.extend(self.geo.signature),
            0x56 => r.out.push(0x00),
            0x51 => {
                r.out.push(OK);
                r.done = Some(self.flash.image());
                return;
            }
            _ => {}
        }
        r.out.push(OK);
    }
}
