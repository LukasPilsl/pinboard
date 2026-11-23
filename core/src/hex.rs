//! Intel HEX loader. Produces a flat flash image starting at address 0.
use std::fmt;

/// Upper bound for a flash image (the 2560 has 256 KiB; leave headroom).
const MAX_IMAGE: usize = 16 * 1024 * 1024;

#[derive(Debug, PartialEq, Eq)]
pub enum HexError {
    /// Line `n` (1-based) is malformed.
    Malformed(usize),
    BadChecksum(usize),
    UnsupportedRecord(usize, u8),
    /// Image would exceed the size limit.
    TooLarge,
}

impl fmt::Display for HexError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            HexError::Malformed(n) => write!(f, "malformed HEX record on line {n}"),
            HexError::BadChecksum(n) => write!(f, "bad checksum on line {n}"),
            HexError::UnsupportedRecord(n, t) => {
                write!(f, "unsupported record type {t:02X} on line {n}")
            }
            HexError::TooLarge => write!(f, "HEX image too large"),
        }
    }
}
impl std::error::Error for HexError {}

/// Parse Intel HEX text into a byte image. Gaps are filled with 0xFF.
/// Supports record types 00 (data), 01 (EOF), 02/04 (extended address);
/// 03/05 (start address) are ignored.
pub fn load(text: &str) -> Result<Vec<u8>, HexError> {
    let mut image: Vec<u8> = Vec::new();
    let mut base: usize = 0;
    let mut eof = false;
    for (i, line) in text.lines().enumerate() {
        let n = i + 1;
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        if eof {
            return Err(HexError::Malformed(n));
        }
        let body = line.strip_prefix(':').ok_or(HexError::Malformed(n))?;
        if body.len() % 2 != 0 || body.len() < 10 || !body.is_ascii() {
            return Err(HexError::Malformed(n));
        }
        let bytes: Vec<u8> = (0..body.len() / 2)
            .map(|j| u8::from_str_radix(&body[2 * j..2 * j + 2], 16))
            .collect::<Result<_, _>>()
            .map_err(|_| HexError::Malformed(n))?;
        let len = bytes[0] as usize;
        if bytes.len() != len + 5 {
            return Err(HexError::Malformed(n));
        }
        let sum = bytes.iter().fold(0u8, |a, b| a.wrapping_add(*b));
        if sum != 0 {
            return Err(HexError::BadChecksum(n));
        }
        let addr = ((bytes[1] as usize) << 8) | bytes[2] as usize;
        let data = &bytes[4..4 + len];
        match bytes[3] {
            0x00 => {
                let start = base + addr;
                let end = start + len;
                if end > MAX_IMAGE {
                    return Err(HexError::TooLarge);
                }
                if image.len() < end {
                    image.resize(end, 0xFF);
                }
                image[start..end].copy_from_slice(data);
            }
            0x01 => eof = true,
            0x02 | 0x04 => {
                if len != 2 {
                    return Err(HexError::Malformed(n));
                }
                let v = ((data[0] as usize) << 8) | data[1] as usize;
                base = if bytes[3] == 0x02 { v << 4 } else { v << 16 };
            }
            0x03 | 0x05 => {}
            t => return Err(HexError::UnsupportedRecord(n, t)),
        }
    }
    Ok(image)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn valid_with_gap_and_extended_address() {
        let hex = ":020000040001F9\n:0100000055AA\n:00000001FF\n";
        let img = load(hex).unwrap();
        assert_eq!(img.len(), 0x10001);
        assert_eq!(img[0x10000], 0x55);
        assert_eq!(img[0], 0xFF);
    }

    #[test]
    fn simple_data() {
        let img = load(":040000000C9400005C\n:00000001FF").unwrap();
        assert_eq!(img, vec![0x0C, 0x94, 0x00, 0x00]);
    }

    #[test]
    fn bad_checksum() {
        assert_eq!(
            load(":040000000C9400005D\n:00000001FF"),
            Err(HexError::BadChecksum(1))
        );
    }

    #[test]
    fn malformed() {
        assert_eq!(load("0400"), Err(HexError::Malformed(1)));
        assert_eq!(load(":04000000ZZ"), Err(HexError::Malformed(1)));
    }
}
