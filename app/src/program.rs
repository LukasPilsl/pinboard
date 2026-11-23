//! Pure analysis of a compiled Intel HEX program against a board, plus sketch-source discovery
//! and a bounded disassembly listing. No GUI dependencies; never panics on any input.
use pinboard_core::board::Board;
use pinboard_core::cpu::{decode, Instruction};
use pinboard_core::hex::{self, HexError};
use std::io::Read;
use std::path::{Path, PathBuf};

/// Source view cap: lines shown from the sketch.
pub const SOURCE_MAX_LINES: usize = 2000;
/// Source read cap in bytes (bounds memory for huge or binary files).
pub const SOURCE_MAX_BYTES: u64 = 1 << 20;
/// Disassembly cap: instructions listed.
pub const DISASM_MAX: usize = 200;
/// Largest vector table on the supported MCUs (ATmega2560: 57 vectors incl. reset).
const MEGA_VECTORS: usize = 57;

/// One vector-table slot, decoded from its first flash word (targets are byte addresses).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum VectorKind {
    /// Erased flash (0xFFFF): vector not used.
    #[default]
    Unused,
    Jmp(u32),
    Rjmp(u32),
    /// Anything else (e.g. a NOP or a data word).
    Other,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VectorInfo {
    /// 0 is reset.
    pub number: usize,
    pub word: u16,
    pub kind: VectorKind,
}

/// A run of unprogrammed (0xFF) bytes inside the program.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Gap {
    pub start: usize,
    pub len: usize,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct ProgramInfo {
    /// Flat image length in bytes (highest data address + 1). This is what the emulator loads.
    pub size: usize,
    /// Bytes that are not 0xFF.
    pub programmed: usize,
    /// First and one-past-last programmed byte.
    pub start: Option<usize>,
    pub end: Option<usize>,
    pub largest_gap: Option<Gap>,
    pub flash_bytes: Option<usize>,
    pub flash_used_pct: Option<f64>,
    /// Vector table for the board's MCU (empty when the MCU is unknown).
    pub vectors: Vec<VectorInfo>,
    /// Byte address the reset vector jumps to, when it is a JMP or RJMP.
    pub reset_target: Option<u32>,
    /// CRC-32 (IEEE) of the flat image.
    pub checksum: u32,
    /// False when the image exceeds the board flash or its vector table is for another MCU.
    pub fits_board: bool,
    pub warnings: Vec<String>,
}

/// One disassembled instruction.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DisasmLine {
    /// Byte address.
    pub addr: usize,
    /// Raw words, e.g. "940C 0034" for a two-word JMP.
    pub raw: String,
    pub mnemonic: String,
    /// Debug-formatted operands from core's decoder, e.g. "{ k: 52 }" (empty when none).
    pub operands: String,
}

/// Sketch source read for display.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceView {
    pub path: PathBuf,
    pub lines: Vec<String>,
    /// True when the file was cut at `SOURCE_MAX_LINES` lines or `SOURCE_MAX_BYTES` bytes.
    pub truncated: bool,
}

/// Everything the code panel shows for one hex file on one board.
#[derive(Debug, Clone)]
pub struct ProgramView {
    pub hex_path: String,
    /// Board directory name (e.g. "uno").
    pub board: String,
    pub info: ProgramInfo,
    pub source: Option<SourceView>,
    pub disasm: Vec<DisasmLine>,
}

/// Vector-table entries for a board MCU, or `None` when the MCU is not known.
pub fn vector_count(mcu: &str) -> Option<usize> {
    match mcu {
        "ATmega328P" => Some(26),
        "ATmega2560" => Some(MEGA_VECTORS),
        _ => None,
    }
}

/// CRC-32 (IEEE 802.3, reflected, as used by zlib). Table-driven, no dependency.
pub fn crc32(data: &[u8]) -> u32 {
    let mut table = [0u32; 256];
    for (i, slot) in table.iter_mut().enumerate() {
        let mut c = i as u32;
        for _ in 0..8 {
            c = if c & 1 != 0 {
                0xEDB8_8320 ^ (c >> 1)
            } else {
                c >> 1
            };
        }
        *slot = c;
    }
    !data.iter().fold(!0u32, |crc, &b| {
        table[((crc ^ u32::from(b)) & 0xFF) as usize] ^ (crc >> 8)
    })
}

/// Analyze Intel HEX text for `board`. Invalid HEX yields `fits_board: false` and a warning.
pub fn analyze(hex_text: &str, board: &Board) -> ProgramInfo {
    analyze_parsed(hex::load(hex_text), board)
}

fn analyze_parsed(parsed: Result<Vec<u8>, HexError>, board: &Board) -> ProgramInfo {
    let flash_bytes = board
        .memory
        .as_ref()
        .and_then(|m| m.flash_bytes)
        .map(|b| b as usize)
        .filter(|&b| b > 0);
    let image = match parsed {
        Ok(image) => image,
        Err(e) => {
            return ProgramInfo {
                flash_bytes,
                warnings: vec![format!("invalid HEX: {e}")],
                ..ProgramInfo::default()
            };
        }
    };
    let mut warnings = Vec::new();
    let size = image.len();
    let programmed = image.iter().filter(|&&b| b != 0xFF).count();
    let start = image.iter().position(|&b| b != 0xFF);
    let end = image.iter().rposition(|&b| b != 0xFF).map(|i| i + 1);
    let largest_gap = largest_gap(&image, end);

    let vectors: Vec<VectorInfo> = match vector_count(&board.mcu) {
        Some(n) => (0..n).map(|v| decode_vector(&image, v)).collect(),
        None => {
            warnings.push(format!(
                "unknown MCU '{}': vector table not checked",
                board.mcu
            ));
            Vec::new()
        }
    };
    let reset_target = vectors.first().and_then(|v| match v.kind {
        VectorKind::Jmp(t) | VectorKind::Rjmp(t) => Some(t),
        _ => None,
    });

    let mut fits_board = true;
    if size == 0 {
        warnings.push("image is empty: the HEX file has no data records".into());
    } else if programmed == 0 {
        warnings.push("image contains only 0xFF bytes: no program".into());
    }
    if size > 0 && size < 4 {
        warnings.push("image is shorter than the reset vector (4 bytes): no reset vector".into());
    } else if let Some(reset) = vectors.first() {
        match reset.kind {
            VectorKind::Unused => {
                warnings.push("no reset vector: vector 0 is erased (0xFFFF)".into());
            }
            VectorKind::Other => {
                warnings.push(format!(
                    "reset vector is not a JMP or RJMP (word 0x{:04X})",
                    reset.word
                ));
            }
            VectorKind::Jmp(_) | VectorKind::Rjmp(_) => {}
        }
    }

    // Vector targets must land inside the image; a foreign table usually does not.
    let outside: Vec<(usize, u32)> = vectors
        .iter()
        .filter_map(|v| match v.kind {
            VectorKind::Jmp(t) | VectorKind::Rjmp(t) if t as usize >= size => Some((v.number, t)),
            _ => None,
        })
        .collect();
    if let Some(&(number, target)) = outside.first() {
        warnings.push(format!(
            "{} vector(s) jump outside the {size}-byte image (vector {number} to 0x{target:04X}): wrong MCU?",
            outside.len()
        ));
    }

    // An ATmega2560 image has JMPs in vector slots past the ATmega328P's 26 vectors.
    if let Some(n) = vector_count(&board.mcu).filter(|&n| n < MEGA_VECTORS) {
        let extra = (0..MEGA_VECTORS).skip(n).map(|v| decode_vector(&image, v));
        let (mut all_jmp_or_erased, mut any_jmp) = (true, false);
        for v in extra {
            match v.kind {
                VectorKind::Jmp(_) => any_jmp = true,
                VectorKind::Unused => {}
                _ => all_jmp_or_erased = false,
            }
        }
        if all_jmp_or_erased && any_jmp {
            fits_board = false;
            warnings.push(format!(
                "vector table continues past vector {} with JMPs: this looks like an ATmega2560 program, board is {}",
                n - 1,
                board.mcu
            ));
        }
    }

    let flash_used_pct = flash_bytes.map(|f| size as f64 * 100.0 / f as f64);
    match flash_bytes {
        Some(f) if size > f => {
            fits_board = false;
            warnings.push(format!(
                "program is {size} bytes, larger than {} flash ({f} bytes)",
                board.name
            ));
        }
        Some(_) => {}
        None => warnings.push("board flash size unknown: program size not checked".into()),
    }

    ProgramInfo {
        size,
        programmed,
        start,
        end,
        largest_gap,
        flash_bytes,
        flash_used_pct,
        vectors,
        reset_target,
        checksum: crc32(&image),
        fits_board,
        warnings,
    }
}

/// Build the full panel view for a hex text already read from `hex_path`.
pub fn view(hex_path: &str, hex_text: &str, board_name: &str, board: &Board) -> ProgramView {
    let disasm = match hex::load(hex_text) {
        Ok(image) => disassemble(&image, DISASM_MAX),
        Err(_) => Vec::new(),
    };
    ProgramView {
        hex_path: hex_path.to_string(),
        board: board_name.to_string(),
        info: analyze(hex_text, board),
        source: find_source(Path::new(hex_path)).and_then(|p| read_source(&p).ok()),
        disasm,
    }
}

fn word_at(image: &[u8], word: usize) -> u16 {
    let i = word.saturating_mul(2);
    let lo = image.get(i).copied().unwrap_or(0xFF);
    let hi = image.get(i + 1).copied().unwrap_or(0xFF);
    u16::from_le_bytes([lo, hi])
}

fn decode_vector(image: &[u8], number: usize) -> VectorInfo {
    let pc = number * 2;
    let word = word_at(image, pc);
    let kind = if word == 0xFFFF {
        VectorKind::Unused
    } else {
        match decode(word, word_at(image, pc + 1)) {
            Instruction::Jmp { k } => VectorKind::Jmp(k.saturating_mul(2)),
            Instruction::Rjmp { k } => {
                let target_word = pc as i64 + 1 + i64::from(k);
                match u32::try_from(target_word) {
                    Ok(t) => VectorKind::Rjmp(t.saturating_mul(2)),
                    Err(_) => VectorKind::Other,
                }
            }
            _ => VectorKind::Other,
        }
    };
    VectorInfo { number, word, kind }
}

/// Longest run of 0xFF bytes in `[0, end)`, leading run included; the first one wins on ties.
fn largest_gap(image: &[u8], end: Option<usize>) -> Option<Gap> {
    let e = end?;
    let mut best: Option<Gap> = None;
    let mut run: Option<usize> = None;
    for (i, &b) in image.iter().enumerate().take(e) {
        if b == 0xFF {
            run.get_or_insert(i);
        } else if let Some(r) = run.take() {
            let len = i - r;
            if best.is_none_or(|g| len > g.len) {
                best = Some(Gap { start: r, len });
            }
        }
    }
    best
}

/// Linear-sweep disassembly from address 0 (the vector table is decoded too), at most `max`
/// instructions. Stops before an instruction cut off by the end of the image.
pub fn disassemble(image: &[u8], max: usize) -> Vec<DisasmLine> {
    let words = image.len() / 2;
    let mut out = Vec::new();
    let mut w = 0;
    while w < words && out.len() < max {
        let op = word_at(image, w);
        let instr = decode(op, word_at(image, w + 1));
        let len = instr.words() as usize;
        if w + len > words {
            break;
        }
        let dbg = format!("{instr:?}");
        let split = dbg.find([' ', '{']).unwrap_or(dbg.len());
        let raw = if len == 2 {
            format!("{op:04X} {:04X}", word_at(image, w + 1))
        } else {
            format!("{op:04X}")
        };
        out.push(DisasmLine {
            addr: w * 2,
            raw,
            mnemonic: instr.name(),
            operands: dbg[split..].trim().to_string(),
        });
        w += len;
    }
    out
}

/// Find the sketch next to a hex file. Tried in order, for stem S (and, for names like
/// `blink_uno`, the part before the last `_`, as B): `<dir>/S.ino`, `<dir>/S/S.ino`,
/// `<dir>/../S/S.ino`, then the same three for B. `firmware/out/blink_uno.hex` finds
/// `firmware/blink/blink.ino`.
pub fn find_source(hex_path: &Path) -> Option<PathBuf> {
    let stem = hex_path.file_stem()?.to_str()?;
    let dir = match hex_path.parent() {
        Some(p) if !p.as_os_str().is_empty() => p,
        _ => Path::new("."),
    };
    let mut names = vec![stem.to_string()];
    if let Some((base, _)) = stem.rsplit_once('_') {
        if !base.is_empty() {
            names.push(base.to_string());
        }
    }
    for name in names {
        let file = format!("{name}.ino");
        let candidates = [
            dir.join(&file),
            dir.join(&name).join(&file),
            dir.join("..").join(&name).join(&file),
        ];
        if let Some(found) = candidates.into_iter().find(|c| c.is_file()) {
            return Some(found);
        }
    }
    None
}

/// Read a sketch for display, capped at `SOURCE_MAX_LINES` lines and `SOURCE_MAX_BYTES` bytes.
/// Invalid UTF-8 is replaced; tabs become four spaces.
pub fn read_source(path: &Path) -> std::io::Result<SourceView> {
    let mut buf = Vec::new();
    std::fs::File::open(path)?
        .take(SOURCE_MAX_BYTES + 1)
        .read_to_end(&mut buf)?;
    let mut truncated = buf.len() as u64 > SOURCE_MAX_BYTES;
    buf.truncate(SOURCE_MAX_BYTES as usize);
    let text = String::from_utf8_lossy(&buf);
    let mut lines: Vec<String> = text
        .lines()
        .take(SOURCE_MAX_LINES + 1)
        .map(|l| l.replace('\t', "    "))
        .collect();
    if lines.len() > SOURCE_MAX_LINES {
        truncated = true;
    }
    lines.truncate(SOURCE_MAX_LINES);
    Ok(SourceView {
        path: path.to_path_buf(),
        lines,
        truncated,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    fn board(dir: &str) -> Board {
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("boards")
            .join(dir)
            .join("board.toml");
        Board::load(path).expect("board file")
    }

    fn firmware(rel: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("firmware")
            .join(rel)
    }

    fn read(rel: &str) -> String {
        std::fs::read_to_string(firmware(rel)).expect("firmware hex")
    }

    /// Intel HEX text for `data` placed at `base` (16 bytes per record, EOF record appended).
    fn ihex(data: &[u8], base: usize) -> String {
        let mut out = String::new();
        for (i, chunk) in data.chunks(16).enumerate() {
            let addr = base + i * 16;
            let mut rec = vec![chunk.len() as u8, (addr >> 8) as u8, addr as u8, 0];
            rec.extend_from_slice(chunk);
            let sum = rec.iter().fold(0u8, |a, b| a.wrapping_add(*b));
            let body: String = rec.iter().map(|b| format!("{b:02X}")).collect();
            out.push_str(&format!(":{body}{:02X}\n", sum.wrapping_neg()));
        }
        out.push_str(":00000001FF\n");
        out
    }

    #[test]
    fn crc32_check_value() {
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
        assert_eq!(crc32(b""), 0);
    }

    #[test]
    fn blink_uno_fits_and_vectors_decode() {
        let info = analyze(&read("out/blink_uno.hex"), &board("uno"));
        assert!(info.fits_board, "warnings: {:?}", info.warnings);
        assert!(info.warnings.is_empty(), "warnings: {:?}", info.warnings);
        assert_eq!(info.vectors.len(), 26);
        assert_eq!(info.vectors[0].kind, VectorKind::Jmp(0x68));
        assert_eq!(info.vectors[1].kind, VectorKind::Jmp(0x8C));
        assert_eq!(info.reset_target, Some(0x68));
        assert!(info.size > 0 && info.size < 2048, "size {}", info.size);
        assert_eq!(info.start, Some(0));
        let pct = info.flash_used_pct.unwrap();
        assert!(pct > 0.0 && pct < 10.0, "pct {pct}");
    }

    #[test]
    fn blink_mega_on_uno_is_flagged_by_vector_table() {
        let info = analyze(&read("out/blink_mega2560.hex"), &board("uno"));
        assert!(!info.fits_board);
        assert!(
            info.warnings.iter().any(|w| w.contains("ATmega2560")),
            "warnings: {:?}",
            info.warnings
        );
        // The same image is fine on the Mega.
        let mega = analyze(&read("out/blink_mega2560.hex"), &board("mega2560"));
        assert!(mega.fits_board, "warnings: {:?}", mega.warnings);
    }

    #[test]
    fn image_larger_than_uno_flash_is_flagged() {
        let mut data = vec![0x0Cu8, 0x94, 0x00, 0x00];
        data.resize(40 * 1024, 0x01);
        let info = analyze(&ihex(&data, 0), &board("uno"));
        assert!(!info.fits_board);
        assert_eq!(info.flash_bytes, Some(32768));
        assert!(info.warnings.iter().any(|w| w.contains("larger than")));
        assert!(info.flash_used_pct.unwrap() > 100.0);
    }

    #[test]
    fn empty_hex_warns() {
        for text in ["", "   \n\n", ":00000001FF\n"] {
            let info = analyze(text, &board("uno"));
            assert_eq!(info.size, 0);
            assert_eq!(info.start, None);
            assert_eq!(info.reset_target, None);
            assert!(
                info.warnings.iter().any(|w| w.contains("empty")),
                "warnings: {:?}",
                info.warnings
            );
        }
    }

    #[test]
    fn high_data_only_has_no_reset_vector() {
        let info = analyze(&ihex(&[0x55], 0x7000), &board("uno"));
        assert_eq!(info.size, 0x7001);
        assert_eq!(info.programmed, 1);
        assert_eq!(info.start, Some(0x7000));
        assert_eq!(info.end, Some(0x7001));
        assert_eq!(info.reset_target, None);
        assert!(info.fits_board);
        assert!(info.warnings.iter().any(|w| w.contains("reset vector")));
        let gap = info.largest_gap.unwrap();
        assert_eq!(gap.start, 0);
        assert_eq!(gap.len, 0x7000);
    }

    #[test]
    fn invalid_hex_is_reported_not_panicking() {
        let info = analyze("not hex", &board("uno"));
        assert!(!info.fits_board);
        assert!(info.warnings[0].starts_with("invalid HEX"));
    }

    #[test]
    fn garbage_input_never_panics() {
        let uno = board("uno");
        let mut seed: u32 = 0x1234_5678;
        for round in 0..200 {
            let len = (round * 37) % 97;
            let data: Vec<u8> = (0..len)
                .map(|_| {
                    seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12345);
                    (seed >> 16) as u8
                })
                .collect();
            let _ = analyze(&ihex(&data, (round * 4099) % 0x9000), &uno);
            let _ = analyze(&String::from_utf8_lossy(&data), &uno);
        }
        // One-byte and three-byte images: no reset vector, no out-of-bounds reads.
        let one = analyze(&ihex(&[0x0C], 0), &uno);
        assert!(one.warnings.iter().any(|w| w.contains("shorter")));
        let _ = analyze(&ihex(&[0x0C, 0x94, 0x00], 0), &uno);
    }

    #[test]
    fn disassembly_of_blink_starts_with_jmp_table() {
        let image = hex::load(&read("out/blink_uno.hex")).unwrap();
        let lines = disassemble(&image, DISASM_MAX);
        assert!(lines.len() > 2);
        assert_eq!(lines[0].addr, 0);
        assert_eq!(lines[0].mnemonic, "JMP");
        assert_eq!(lines[0].raw, "940C 0034");
        assert_eq!(lines[0].operands, "{ k: 52 }");
        assert_eq!(lines[1].addr, 4);
        assert_eq!(lines[1].mnemonic, "JMP");
        assert_eq!(lines[1].operands, "{ k: 70 }");
        assert!(lines.len() <= DISASM_MAX);
    }

    #[test]
    fn disassembly_is_capped() {
        let image = hex::load(&read("out/blink_mega2560.hex")).unwrap();
        assert_eq!(disassemble(&image, 5).len(), 5);
        assert!(disassemble(&[], 10).is_empty());
        // A two-word instruction cut off at the end is not listed.
        assert!(disassemble(&[0x0C, 0x94, 0x00], 10).is_empty());
    }

    #[test]
    fn source_found_for_blink_hex() {
        let found = find_source(&firmware("out/blink_uno.hex")).expect("blink.ino");
        assert_eq!(
            found.canonicalize().unwrap(),
            firmware("blink/blink.ino").canonicalize().unwrap()
        );
        let src = read_source(&found).unwrap();
        assert!(!src.truncated);
        assert!(src.lines.iter().any(|l| l.contains("PINB")));
    }

    #[test]
    fn source_missing_returns_none() {
        assert_eq!(find_source(Path::new("/nonexistent/dir/prog.hex")), None);
    }

    #[test]
    fn source_read_is_capped() {
        let dir = std::env::temp_dir().join(format!("pinboard_src_cap_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("long.ino");
        let text: String = (0..2500).map(|i| format!("line {i}\n")).collect();
        std::fs::write(&path, text).unwrap();
        let src = read_source(&path).unwrap();
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(src.lines.len(), SOURCE_MAX_LINES);
        assert!(src.truncated);
    }

    #[test]
    fn view_bundles_info_source_and_disassembly() {
        let text = read("out/blink_uno.hex");
        let path = firmware("out/blink_uno.hex");
        let v = view(path.to_str().unwrap(), &text, "uno", &board("uno"));
        assert_eq!(v.board, "uno");
        assert!(v.info.fits_board);
        assert!(v.source.is_some());
        assert!(v.disasm.len() <= DISASM_MAX);
        assert!(!v.disasm.is_empty());
    }
}
