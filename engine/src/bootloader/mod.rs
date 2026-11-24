//! Bootloader emulation for the Arduino IDE upload path (Roadmap Phase 6).
//!
//! The IDE runs avrdude (`-carduino` STK500v1 for the Uno, `-cwiring` STK500v2 for the Mega)
//! against the virtual serial port. A real board resets on DTR and the bootloader answers;
//! the virtual port carries no DTR (macOS ptys), so the [`Router`] watches the byte stream
//! for the first protocol sync and switches from "bytes for USART0" to "bytes for the
//! bootloader responder". On leave-progmode the programmed image is handed back.
pub mod stk500v1;
pub mod stk500v2;

/// Which bootloader protocol a board speaks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Protocol {
    /// Optiboot, STK500v1 (Uno).
    V1,
    /// Wiring bootloader, STK500v2 (Mega 2560).
    V2,
}

impl Protocol {
    /// Protocol and flash geometry for a board id (`uno`, `mega2560`).
    pub fn for_board(board: &str) -> Option<(Protocol, Geometry)> {
        match board {
            "uno" => Some((Protocol::V1, Geometry::UNO)),
            "mega2560" => Some((Protocol::V2, Geometry::MEGA)),
            _ => None,
        }
    }
}

/// Flash size and device signature of the target.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Geometry {
    pub flash_bytes: usize,
    pub signature: [u8; 3],
    /// Factory/Arduino fuses: low, high, extended, lock.
    pub fuses: [u8; 4],
}

impl Geometry {
    /// Answer a 4-byte AVR ISP read command (signature, fuses, lock, calibration).
    pub fn isp_read(&self, cmd: &[u8]) -> u8 {
        let b = |i: usize| cmd.get(i).copied().unwrap_or(0);
        match (b(0), b(1)) {
            (0x30, _) => self.signature.get(b(2) as usize).copied().unwrap_or(0),
            (0x50, 0x00) => self.fuses[0],
            (0x58, 0x08) => self.fuses[1],
            (0x50, 0x08) => self.fuses[2],
            (0x58, 0x00) => self.fuses[3],
            _ => 0,
        }
    }
}

impl Geometry {
    pub const UNO: Geometry = Geometry {
        flash_bytes: 0x8000,
        signature: [0x1E, 0x95, 0x0F],
        fuses: [0xFF, 0xDE, 0xFD, 0xCF],
    };
    pub const MEGA: Geometry = Geometry {
        flash_bytes: 0x4_0000,
        signature: [0x1E, 0x98, 0x01],
        fuses: [0xFF, 0xD8, 0xFD, 0xCF],
    };
}

/// Flash being written by an upload.
pub(crate) struct FlashBuf {
    pub data: Vec<u8>,
    /// One past the highest byte written.
    pub extent: usize,
    pub touched: bool,
}

impl FlashBuf {
    pub fn new(size: usize) -> Self {
        FlashBuf {
            data: vec![0xFF; size],
            extent: 0,
            touched: false,
        }
    }
    pub fn erase(&mut self) {
        self.data.iter_mut().for_each(|b| *b = 0xFF);
        self.extent = 0;
        self.touched = true;
    }
    pub fn write(&mut self, addr: usize, bytes: &[u8]) {
        let end = addr.saturating_add(bytes.len());
        if end > self.data.len() {
            return; // beyond flash: ignored
        }
        self.data[addr..end].copy_from_slice(bytes);
        self.extent = self.extent.max(end);
        self.touched = true;
    }
    pub fn read(&self, addr: usize, len: usize) -> Vec<u8> {
        (addr..addr.saturating_add(len))
            .map(|a| self.data.get(a).copied().unwrap_or(0xFF))
            .collect()
    }
    pub fn image(&self) -> Option<Vec<u8>> {
        self.touched.then(|| self.data[..self.extent].to_vec())
    }
}

/// What a responder did with the bytes it was fed.
#[derive(Debug, Default, PartialEq)]
pub struct Reply {
    /// Bytes for the client (avrdude).
    pub out: Vec<u8>,
    /// Set once the client left programming mode: the session is over. `Some(None)` means
    /// nothing was written (just run the old program), `Some(Some(image))` a new image.
    pub done: Option<Option<Vec<u8>>>,
}

enum Responder {
    V1(stk500v1::Responder),
    V2(stk500v2::Responder),
}

impl Responder {
    fn new(p: Protocol, g: Geometry) -> Self {
        match p {
            Protocol::V1 => Responder::V1(stk500v1::Responder::new(g)),
            Protocol::V2 => Responder::V2(stk500v2::Responder::new(g)),
        }
    }
    fn feed(&mut self, b: u8, r: &mut Reply) {
        match self {
            Responder::V1(x) => x.feed(b, r),
            Responder::V2(x) => x.feed(b, r),
        }
    }
}

/// What `Router::feed` wants the caller to do with the bytes.
#[derive(Debug, Default, PartialEq)]
pub struct Routed {
    /// Bytes for USART0's receiver.
    pub to_usart: Vec<u8>,
    /// Bytes for the client on the port.
    pub to_port: Vec<u8>,
    /// The bootloader just took over: stop the sketch.
    pub entered: bool,
    /// The session ended; see [`Reply::done`].
    pub finished: Option<Option<Vec<u8>>>,
}

/// Consecutive STK500v1 GET_SYNC pairs required before the bootloader takes over.
pub const SYNC_REPEATS: usize = 3;

#[derive(PartialEq)]
enum Match {
    No,
    Partial,
    Full,
}

/// Splits the port's byte stream between USART0 and the bootloader responder.
pub struct Router {
    protocol: Protocol,
    geometry: Geometry,
    hold: Vec<u8>,
    active: Option<Responder>,
}

impl Router {
    pub fn new(protocol: Protocol, geometry: Geometry) -> Router {
        Router {
            protocol,
            geometry,
            hold: Vec::new(),
            active: None,
        }
    }

    pub fn in_bootloader(&self) -> bool {
        self.active.is_some()
    }

    fn matches(&self, buf: &[u8]) -> Match {
        match self.protocol {
            // avrdude's stk500_getsync sends GET_SYNC (30 20) back to back several times
            // (two drained probes, then the retry loop). Plain text such as "0 " or
            // "value 0 \n" must not enter the bootloader, so require SYNC_REPEATS pairs.
            Protocol::V1 => {
                let ok = buf
                    .iter()
                    .enumerate()
                    .all(|(i, &b)| b == if i % 2 == 0 { 0x30 } else { 0x20 });
                if !ok {
                    Match::No
                } else if buf.len() >= 2 * SYNC_REPEATS {
                    Match::Full
                } else {
                    Match::Partial
                }
            }
            // SIGN_ON frame 1B seq 00 01 0E 01 plus a correct XOR checksum.
            Protocol::V2 => {
                let ok = buf.iter().enumerate().all(|(i, &b)| match i {
                    0 => b == 0x1B,
                    1 => true,
                    2 => b == 0x00,
                    3 => b == 0x01,
                    4 => b == 0x0E,
                    5 => b == 0x01,
                    6 => b == buf[..6].iter().fold(0u8, |a, x| a ^ x),
                    _ => false,
                });
                if !ok {
                    Match::No
                } else if buf.len() >= 7 {
                    Match::Full
                } else {
                    Match::Partial
                }
            }
        }
    }

    /// Feed bytes that arrived on the port.
    pub fn feed(&mut self, bytes: &[u8]) -> Routed {
        let mut out = Routed::default();
        for &b in bytes {
            if let Some(r) = self.active.as_mut() {
                let mut reply = Reply::default();
                r.feed(b, &mut reply);
                out.to_port.extend(reply.out);
                if let Some(d) = reply.done {
                    self.active = None;
                    out.finished = Some(d);
                }
                continue;
            }
            self.hold.push(b);
            loop {
                match self.matches(&self.hold) {
                    Match::Partial => break,
                    Match::Full => {
                        let mut r = Responder::new(self.protocol, self.geometry);
                        let mut reply = Reply::default();
                        let held = std::mem::take(&mut self.hold);
                        // Earlier sync probes were silent; answer only the last one so the
                        // client does not see stale replies.
                        let from = if self.protocol == Protocol::V1 {
                            held.len() - 2
                        } else {
                            0
                        };
                        for &h in &held[from..] {
                            r.feed(h, &mut reply);
                        }
                        out.to_port.extend(reply.out);
                        self.active = Some(r);
                        out.entered = true;
                        break;
                    }
                    Match::No => {
                        // Not a sync: the first byte belongs to the sketch; re-check the rest.
                        out.to_usart.push(self.hold.remove(0));
                        if self.hold.is_empty() {
                            break;
                        }
                    }
                }
            }
        }
        out
    }

    /// Release a partially matched sync prefix to USART0, in order (call when the port
    /// has been idle for longer than the gap between avrdude's sync attempts).
    pub fn flush_held(&mut self) -> Vec<u8> {
        std::mem::take(&mut self.hold)
    }

    /// Abandon a stalled session (client vanished). Returns true if one was active.
    pub fn abort(&mut self) -> bool {
        self.active.take().is_some()
    }
}

#[cfg(test)]
mod tests;

/// Intel HEX text for `image` (16-byte data records, extended linear addresses above 64 KiB).
pub fn image_to_hex(image: &[u8]) -> String {
    let mut s = String::new();
    let rec = |s: &mut String, addr: u16, ty: u8, data: &[u8]| {
        let mut sum = (data.len() as u8)
            .wrapping_add((addr >> 8) as u8)
            .wrapping_add(addr as u8)
            .wrapping_add(ty);
        s.push_str(&format!(":{:02X}{:04X}{:02X}", data.len(), addr, ty));
        for b in data {
            s.push_str(&format!("{b:02X}"));
            sum = sum.wrapping_add(*b);
        }
        s.push_str(&format!("{:02X}\n", sum.wrapping_neg()));
    };
    let mut upper = usize::MAX;
    for (i, chunk) in image.chunks(16).enumerate() {
        let addr = i * 16;
        let hi = addr >> 16;
        if hi != upper {
            upper = hi;
            rec(&mut s, 0, 0x04, &[(hi >> 8) as u8, hi as u8]);
        }
        rec(&mut s, addr as u16, 0x00, chunk);
    }
    rec(&mut s, 0, 0x01, &[]);
    s
}
