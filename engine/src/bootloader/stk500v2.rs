//! STK500v2 as spoken by the Wiring bootloader on the Mega (avrdude `-cwiring`).
//! Frame: 0x1B seq size_hi size_lo 0x0E body checksum (XOR of all previous bytes).
use super::{FlashBuf, Geometry, Reply};

const START: u8 = 0x1B;
const TOKEN: u8 = 0x0E;
const STATUS_OK: u8 = 0x00;
const STATUS_UNKNOWN: u8 = 0xC0;

pub struct Responder {
    geo: Geometry,
    flash: FlashBuf,
    /// Byte address (LOAD_ADDRESS gives words).
    addr: usize,
    frame: Vec<u8>,
}

impl Responder {
    pub fn new(geo: Geometry) -> Self {
        Responder {
            geo,
            flash: FlashBuf::new(geo.flash_bytes),
            addr: 0,
            frame: Vec::new(),
        }
    }

    pub fn feed(&mut self, b: u8, r: &mut Reply) {
        if self.frame.is_empty() && b != START {
            return;
        }
        self.frame.push(b);
        if self.frame.len() < 5 {
            return;
        }
        if self.frame[4] != TOKEN {
            self.frame.clear();
            return;
        }
        let size = ((self.frame[2] as usize) << 8) | self.frame[3] as usize;
        if self.frame.len() < 5 + size + 1 {
            return;
        }
        let f = std::mem::take(&mut self.frame);
        let sum = f[..f.len() - 1].iter().fold(0u8, |a, b| a ^ b);
        if sum != f[f.len() - 1] {
            // Bad checksum: answer ANSWER_CKSUM_ERROR like the real bootloader.
            let mut out = vec![START, f[1], 0, 1, TOKEN, 0xB0];
            let cs = out.iter().fold(0u8, |a, b| a ^ b);
            out.push(cs);
            r.out.extend(out);
            return;
        }
        let body = self.run(&f[5..5 + size], r);
        let mut out = vec![
            START,
            f[1],
            (body.len() >> 8) as u8,
            body.len() as u8,
            TOKEN,
        ];
        out.extend(body);
        let cs = out.iter().fold(0u8, |a, b| a ^ b);
        out.push(cs);
        r.out.extend(out);
    }

    fn run(&mut self, body: &[u8], r: &mut Reply) -> Vec<u8> {
        let ok = |cmd: u8| vec![cmd, STATUS_OK];
        let Some(&cmd) = body.first() else {
            return vec![0, STATUS_UNKNOWN];
        };
        match cmd {
            0x01 => {
                let mut v = vec![cmd, STATUS_OK, 8];
                v.extend(b"AVRISP_2");
                v
            }
            0x02 | 0x10 => ok(cmd),
            // GET_PARAMETER: HW version, SW major/minor like the Wiring bootloader.
            0x03 => vec![
                cmd,
                STATUS_OK,
                match body.get(1) {
                    Some(0x90) => 0x0F,
                    Some(0x91) => 0x02,
                    Some(0x92) => 0x0A,
                    _ => 0x00,
                },
            ],
            // READ_FUSE/LOCK/SIGNATURE/OSCCAL_ISP: cmd pollIndex c1 c2 c3 c4 -> cmd OK value OK
            0x18 | 0x1A | 0x1B | 0x1C if body.len() >= 6 => {
                vec![cmd, STATUS_OK, self.geo.isp_read(&body[2..6]), STATUS_OK]
            }
            0x12 => {
                self.flash.erase();
                ok(cmd)
            }
            0x11 => {
                r.done = Some(self.flash.image());
                ok(cmd)
            }
            0x06 if body.len() >= 5 => {
                let w = u32::from_be_bytes([body[1] & 0x7F, body[2], body[3], body[4]]);
                self.addr = w as usize * 2;
                ok(cmd)
            }
            0x13 if body.len() >= 10 => {
                let n = ((body[1] as usize) << 8) | body[2] as usize;
                let data = &body[10..body.len().min(10 + n)];
                self.flash.write(self.addr, data);
                self.addr += data.len();
                ok(cmd)
            }
            0x14 if body.len() >= 3 => {
                let n = ((body[1] as usize) << 8) | body[2] as usize;
                let mut v = vec![cmd, STATUS_OK];
                v.extend(self.flash.read(self.addr, n));
                self.addr += n;
                v.push(STATUS_OK);
                v
            }
            0x1D if body.len() >= 4 => {
                let num_rx = body[2] as usize;
                let tx = &body[4..];
                let mut rx = vec![0u8; num_rx];
                for (i, slot) in rx.iter_mut().enumerate().skip(1) {
                    *slot = tx.get(i - 1).copied().unwrap_or(0);
                }
                if num_rx >= 4 {
                    rx[3] = self.geo.isp_read(tx);
                }
                let mut v = vec![cmd, STATUS_OK];
                v.extend(rx);
                v.push(STATUS_OK);
                v
            }
            _ => vec![cmd, STATUS_UNKNOWN],
        }
    }
}
