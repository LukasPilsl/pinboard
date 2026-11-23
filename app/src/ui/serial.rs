//! Serial monitor: shows what the sketch prints on a USART and sends typed text to it.
//!
//! The pure helpers at the top (no egui) turn received bytes into display rows and build the
//! outgoing bytes; they are unit-tested. `show` draws the panel on top of them.
use super::program::plotter_data::PlotterData;
use super::UiCtx;
use crate::emulator::{Command, TxByte, CLOCK_HZ};
use crate::state::LineEnding;
use std::collections::VecDeque;
use std::fmt::Write as _;

/// Bytes kept per USART; the oldest are dropped first.
pub const LOG_CAP: usize = 200_000;
/// USART slots in the log: the largest supported chip (ATmega2560) has four.
const USART_SLOTS: usize = 4;
/// Longest display line. A longer run without a newline is split, so one row stays cheap to draw.
const MAX_LINE: usize = 256;

/// A received byte and the CPU cycle its stop bit ended on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Stamped {
    pub cycle: u64,
    pub byte: u8,
}

/// One display line: bytes up to and including its `\n`, or up to a split point or the end of
/// the log. `start_cycle` is the cycle of its first byte.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Line {
    pub start_cycle: u64,
    pub bytes: Vec<u8>,
}

/// Append one byte, dropping the oldest bytes so at most `cap` remain.
pub fn push_capped(buf: &mut VecDeque<Stamped>, item: Stamped, cap: usize) {
    buf.push_back(item);
    while buf.len() > cap {
        buf.pop_front();
    }
}

/// Split a byte stream into lines at `\n`, splitting runs longer than [`MAX_LINE`].
pub fn split_lines<'a>(bytes: impl IntoIterator<Item = &'a Stamped>) -> Vec<Line> {
    let mut out = Vec::new();
    let mut cur = Line::default();
    for s in bytes {
        if cur.bytes.is_empty() {
            cur.start_cycle = s.cycle;
        }
        cur.bytes.push(s.byte);
        if s.byte == b'\n' || cur.bytes.len() >= MAX_LINE {
            out.push(std::mem::take(&mut cur));
        }
    }
    if !cur.bytes.is_empty() {
        out.push(cur);
    }
    out
}

/// Text of one line: `\r` and `\n` are removed, invalid UTF-8 becomes U+FFFD.
pub fn text_line(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes)
        .chars()
        .filter(|c| !matches!(c, '\r' | '\n'))
        .collect()
}

/// Hex of one line, bytes separated by spaces: `48 69 0D 0A`.
pub fn hex_line(bytes: &[u8]) -> String {
    let mut s = String::with_capacity(bytes.len() * 3);
    for (i, b) in bytes.iter().enumerate() {
        if i > 0 {
            s.push(' ');
        }
        // Writing to a String cannot fail.
        let _ = write!(s, "{b:02X}");
    }
    s
}

/// Timestamp prefix of a line that starts at `cycle`, in seconds of simulated time.
pub fn stamp(cycle: u64, hz: f64) -> String {
    format!("{:>10.6} s ", cycle as f64 / hz)
}

/// Display rows for a set of lines, in text or hex, with optional timestamps.
pub fn render_lines(lines: &[Line], hex: bool, timestamps: bool, hz: f64) -> Vec<String> {
    lines
        .iter()
        .map(|l| {
            let body = if hex {
                hex_line(&l.bytes)
            } else {
                text_line(&l.bytes)
            };
            if timestamps {
                format!("{}{}", stamp(l.start_cycle, hz), body)
            } else {
                body
            }
        })
        .collect()
}

/// Bytes to send for `text` with the chosen line ending appended.
pub fn outgoing_bytes(text: &str, ending: LineEnding) -> Vec<u8> {
    let suffix: &[u8] = match ending {
        LineEnding::None => b"",
        LineEnding::Newline => b"\n",
        LineEnding::CarriageReturn => b"\r",
        LineEnding::Both => b"\r\n",
    };
    let mut v = Vec::with_capacity(text.len() + suffix.len());
    v.extend_from_slice(text.as_bytes());
    v.extend_from_slice(suffix);
    v
}

/// Arduino IDE's name for a USART (`Serial`, `Serial1`, ...).
pub fn usart_label(index: usize) -> String {
    if index == 0 {
        "Serial".into()
    } else {
        format!("Serial{index}")
    }
}

pub fn ending_label(e: LineEnding) -> &'static str {
    match e {
        LineEnding::None => "No line ending",
        LineEnding::Newline => "Newline",
        LineEnding::CarriageReturn => "Carriage return",
        LineEnding::Both => "Both NL & CR",
    }
}

/// Baud rates in the Arduino IDE's Serial Monitor dropdown.
pub const BAUD_RATES: [u32; 13] = [
    300, 1200, 2400, 4800, 9600, 19200, 38400, 57600, 74880, 115200, 230400, 250000, 2_000_000,
];

/// The sketch's baud is derived from UBRR (9600 reads as 9615), so allow 4 percent.
pub fn baud_matches(sketch: u32, picked: u32) -> bool {
    picked != 0 && (f64::from(sketch) - f64::from(picked)).abs() / f64::from(picked) <= 0.04
}

/// The list entry nearest to a measured sketch baud.
pub fn nearest_baud(sketch: u32) -> u32 {
    BAUD_RATES
        .into_iter()
        .min_by_key(|b| b.abs_diff(sketch))
        .unwrap_or(9600)
}

/// Write `text` to `path` through a `<path>.tmp` file and a rename. Refuses an existing
/// target unless `overwrite`. The temp file is removed on any error; a pre-existing `.tmp`
/// is never touched.
pub fn write_text(path: &str, text: &str, overwrite: bool) -> std::io::Result<()> {
    use std::io::{Error, ErrorKind, Write as _};
    let path = path.trim();
    if path.is_empty() {
        return Err(Error::new(ErrorKind::InvalidInput, "Enter a file path"));
    }
    let target = std::path::Path::new(path);
    let mut tmp_name = target.as_os_str().to_owned();
    tmp_name.push(".tmp");
    let tmp = std::path::PathBuf::from(tmp_name);
    let mut f = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&tmp)?;
    let res = (|| {
        f.write_all(text.as_bytes())?;
        f.sync_all()?;
        drop(f);
        if !overwrite && target.exists() {
            return Err(Error::new(
                ErrorKind::AlreadyExists,
                "File exists: pick another name or tick Overwrite",
            ));
        }
        std::fs::rename(&tmp, target)
    })();
    if res.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    res
}

/// Gentle hint when the baud picked in the monitor differs from the one the sketch set.
pub fn baud_mismatch_hint(sketch: Option<u32>, picked: Option<u32>) -> Option<String> {
    match (sketch, picked) {
        (Some(s), Some(p)) if !baud_matches(s, p) => {
            Some(format!("Baud rate mismatch: the sketch uses {s}"))
        }
        _ => None,
    }
}

/// All rows joined for copy / save.
pub fn rows_text(rows: &[String]) -> String {
    let mut s = rows.join("\n");
    if !s.is_empty() {
        s.push('\n');
    }
    s
}

/// Scrolling output area shared by the Build and Program drawers. `shown` limits the rows
/// (pause freezes it); `None` shows all.
pub fn draw_rows(ui: &mut egui::Ui, rows: &[String], shown: Option<usize>, stick: bool) {
    let rows = &rows[..shown.unwrap_or(rows.len()).min(rows.len())];
    let row_h = ui.text_style_height(&egui::TextStyle::Monospace);
    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .stick_to_bottom(stick)
        .show_rows(ui, row_h, rows.len(), |ui, range| {
            for row in &rows[range] {
                ui.monospace(row.as_str());
            }
        });
}

fn baud_text(baud: Option<u32>) -> String {
    match baud {
        Some(b) => format!("{b} baud"),
        None => "baud: not set".into(),
    }
}

/// Identifies the rows in the cache: a change in the log or in the view options rebuilds them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct ViewKey {
    generation: u64,
    usart: usize,
    hex: bool,
    timestamps: bool,
}

/// Received bytes per USART, capped at [`LOG_CAP`] each, with cached display rows.
#[derive(Debug, Default)]
pub struct SerialLog {
    bufs: [VecDeque<Stamped>; USART_SLOTS],
    /// Bumped on every change to the bytes.
    generation: u64,
    cache: Option<(ViewKey, Vec<String>)>,
    /// Plotter data per USART, fed from the same stream as the log.
    plots: [PlotterData; USART_SLOTS],
}

impl SerialLog {
    /// Append newly received bytes (from `Snapshot::serial_tx`). Unknown USARTs are ignored.
    pub fn extend(&mut self, items: &[TxByte]) {
        let mut chunks: [Vec<u8>; USART_SLOTS] = Default::default();
        let mut last = [0u64; USART_SLOTS];
        for t in items {
            if let Some(c) = chunks.get_mut(t.usart) {
                c.push(t.byte);
                last[t.usart] = t.cycle;
            }
        }
        for (i, c) in chunks.iter().enumerate() {
            if !c.is_empty() {
                self.plots[i].feed(c, last[i] as f64 / CLOCK_HZ);
            }
        }
        for t in items {
            if let Some(buf) = self.bufs.get_mut(t.usart) {
                push_capped(
                    buf,
                    Stamped {
                        cycle: t.cycle,
                        byte: t.byte,
                    },
                    LOG_CAP,
                );
            }
        }
        if !items.is_empty() {
            self.generation += 1;
        }
    }

    /// Plotter data of one USART (index clamped).
    pub fn plot_mut(&mut self, usart: usize) -> &mut PlotterData {
        &mut self.plots[usart.min(USART_SLOTS - 1)]
    }

    pub fn clear(&mut self) {
        for b in &mut self.bufs {
            b.clear();
        }
        self.generation += 1;
    }

    /// Display rows of one USART. Rebuilt only when the bytes or the view options change.
    pub fn lines(&mut self, usart: usize, hex: bool, timestamps: bool) -> &[String] {
        let key = ViewKey {
            generation: self.generation,
            usart,
            hex,
            timestamps,
        };
        if !matches!(&self.cache, Some((k, _)) if *k == key) {
            let rows = match self.bufs.get(usart) {
                Some(buf) => render_lines(&split_lines(buf), hex, timestamps, CLOCK_HZ),
                None => Vec::new(),
            };
            self.cache = Some((key, rows));
        }
        match &self.cache {
            Some((_, rows)) => rows,
            None => &[],
        }
    }

    /// Raw bytes of one USART, oldest first.
    #[cfg(test)]
    pub fn bytes(&self, usart: usize) -> Vec<u8> {
        self.bufs
            .get(usart)
            .map(|b| b.iter().map(|s| s.byte).collect())
            .unwrap_or_default()
    }
}

/// Draw the serial monitor: controls, input line, then the output.
pub fn show(ui: &mut egui::Ui, cx: &mut UiCtx) {
    let count = cx.snap.usart_count.max(1);
    let loaded = cx.snap.loaded;
    let emu = cx.emu;
    let baud = cx
        .snap
        .usart_baud
        .get(cx.state.serial.usart)
        .copied()
        .flatten();
    let log = &mut *cx.serial_log;
    let settings = &mut cx.state.serial;
    settings.usart = settings.usart.min(count - 1);
    let usart = settings.usart;

    ui.horizontal(|ui| {
        if count > 1 {
            egui::ComboBox::from_id_salt("serial_usart")
                .selected_text(usart_label(usart))
                .show_ui(ui, |ui| {
                    for i in 0..count {
                        ui.selectable_value(&mut settings.usart, i, usart_label(i));
                    }
                });
        } else {
            ui.label(usart_label(0));
        }
        ui.label(baud_text(baud));
        ui.separator();
        ui.checkbox(&mut settings.auto_scroll, "Auto-scroll");
        ui.checkbox(&mut settings.timestamps, "Timestamps");
        ui.checkbox(&mut settings.hex, "Hex");
        if ui.button("Clear").clicked() {
            log.clear();
        }
    });

    ui.horizontal(|ui| {
        let width = (ui.available_width() - 260.0).max(120.0);
        let edit = ui.add_enabled(
            loaded,
            egui::TextEdit::singleline(&mut settings.input)
                .hint_text("Text to send to the board")
                .desired_width(width),
        );
        let enter = edit.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        egui::ComboBox::from_id_salt("serial_eol")
            .selected_text(ending_label(settings.line_ending))
            .show_ui(ui, |ui| {
                for e in [
                    LineEnding::None,
                    LineEnding::Newline,
                    LineEnding::CarriageReturn,
                    LineEnding::Both,
                ] {
                    ui.selectable_value(&mut settings.line_ending, e, ending_label(e));
                }
            });
        let clicked = ui.add_enabled(loaded, egui::Button::new("Send")).clicked();
        if enter || clicked {
            let bytes = outgoing_bytes(&settings.input, settings.line_ending);
            if !bytes.is_empty() {
                emu.send(Command::SerialRx {
                    index: usart,
                    bytes,
                });
            }
            settings.input.clear();
        }
        if enter {
            edit.request_focus();
        }
    });

    let rows = log.lines(usart, settings.hex, settings.timestamps);
    if rows.is_empty() {
        ui.weak("No output yet.");
    }
    draw_rows(ui, rows, None, settings.auto_scroll);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn st(bytes: &[u8]) -> Vec<Stamped> {
        bytes
            .iter()
            .enumerate()
            .map(|(i, &b)| Stamped {
                cycle: i as u64,
                byte: b,
            })
            .collect()
    }

    #[test]
    fn split_lines_breaks_on_newline_and_keeps_partial_tail() {
        let s = st(b"ab\r\ncd");
        let lines = split_lines(&s);
        assert_eq!(lines.len(), 2);
        assert_eq!(lines[0].bytes, b"ab\r\n");
        assert_eq!(lines[0].start_cycle, 0);
        assert_eq!(lines[1].bytes, b"cd");
        assert_eq!(lines[1].start_cycle, 4);
    }

    #[test]
    fn split_lines_splits_long_runs() {
        let s = st(&vec![b'x'; MAX_LINE * 2 + 5]);
        let lines = split_lines(&s);
        assert_eq!(lines.len(), 3);
        assert!(lines.iter().all(|l| l.bytes.len() <= MAX_LINE));
        assert_eq!(lines[2].bytes.len(), 5);
    }

    #[test]
    fn split_lines_empty_input_has_no_lines() {
        assert!(split_lines(&st(b"")).is_empty());
    }

    #[test]
    fn text_line_strips_cr_lf_and_replaces_invalid_utf8() {
        assert_eq!(text_line(b"Hello 42\r\n"), "Hello 42");
        assert_eq!(text_line(b"a\xFFb\r\n"), "a\u{FFFD}b");
        assert_eq!(text_line(b"caf\xC3\xA9\n"), "caf\u{e9}");
        assert_eq!(text_line(b""), "");
    }

    #[test]
    fn hex_line_formats_bytes() {
        assert_eq!(hex_line(b"Hi\r\n"), "48 69 0D 0A");
        assert_eq!(hex_line(&[0xFF]), "FF");
        assert_eq!(hex_line(&[]), "");
    }

    #[test]
    fn render_adds_timestamps_from_cycles() {
        let lines = [Line {
            start_cycle: 16_000_000,
            bytes: b"ok\n".to_vec(),
        }];
        assert_eq!(render_lines(&lines, false, false, 16e6), ["ok"]);
        assert_eq!(render_lines(&lines, false, true, 16e6), ["  1.000000 s ok"]);
        assert_eq!(render_lines(&lines, true, false, 16e6), ["6F 6B 0A"]);
    }

    #[test]
    fn push_capped_keeps_the_tail() {
        let mut buf = VecDeque::new();
        for s in st(b"abcde") {
            push_capped(&mut buf, s, 3);
        }
        let kept: Vec<u8> = buf.iter().map(|s| s.byte).collect();
        assert_eq!(kept, b"cde");
    }

    #[test]
    fn outgoing_bytes_applies_line_ending() {
        assert_eq!(outgoing_bytes("hi", LineEnding::None), b"hi");
        assert_eq!(outgoing_bytes("hi", LineEnding::Newline), b"hi\n");
        assert_eq!(outgoing_bytes("hi", LineEnding::CarriageReturn), b"hi\r");
        assert_eq!(outgoing_bytes("hi", LineEnding::Both), b"hi\r\n");
        assert_eq!(outgoing_bytes("", LineEnding::None), b"");
    }

    #[test]
    fn log_caps_each_usart_and_ignores_unknown_ones() {
        let mut log = SerialLog::default();
        let items: Vec<TxByte> = (0..LOG_CAP + 10)
            .map(|i| TxByte {
                usart: 0,
                byte: (i % 251) as u8,
                cycle: i as u64,
            })
            .collect();
        log.extend(&items);
        log.extend(&[TxByte {
            usart: 9,
            byte: b'z',
            cycle: 0,
        }]);
        let kept = log.bytes(0);
        assert_eq!(kept.len(), LOG_CAP);
        assert_eq!(kept[0], 10, "oldest bytes must be dropped");
        assert!(log.bytes(1).is_empty());
        assert!(log.lines(9, false, false).is_empty());
    }

    #[test]
    fn lines_follow_new_bytes_and_view_options() {
        let mut log = SerialLog::default();
        log.extend(&[TxByte {
            usart: 0,
            byte: b'a',
            cycle: 0,
        }]);
        assert_eq!(log.lines(0, false, false), ["a"]);
        log.extend(&[
            TxByte {
                usart: 0,
                byte: b'\n',
                cycle: 1,
            },
            TxByte {
                usart: 0,
                byte: b'b',
                cycle: 2,
            },
        ]);
        assert_eq!(log.lines(0, false, false), ["a", "b"]);
        assert_eq!(log.lines(0, true, false), ["61 0A", "62"]);
        log.clear();
        assert!(log.lines(0, false, false).is_empty());
    }

    #[test]
    fn labels_and_defaults() {
        assert_eq!(usart_label(0), "Serial");
        assert_eq!(usart_label(3), "Serial3");
        assert_eq!(baud_text(Some(9600)), "9600 baud");
        assert_eq!(baud_text(None), "baud: not set");
        assert_eq!(baud_mismatch_hint(Some(9600), Some(9600)), None);
        assert_eq!(baud_mismatch_hint(None, Some(9600)), None);
        assert_eq!(
            baud_mismatch_hint(Some(9600), Some(115200)).as_deref(),
            Some("Baud rate mismatch: the sketch uses 9600")
        );
        assert_eq!(rows_text(&["a".into(), "b".into()]), "a\nb\n");
        assert_eq!(rows_text(&[]), "");
        assert_eq!(LineEnding::default(), LineEnding::Newline);
    }

    #[test]
    fn baud_tolerance_and_nearest() {
        assert_eq!(baud_mismatch_hint(Some(9615), Some(9600)), None);
        assert_eq!(baud_mismatch_hint(Some(117_647), Some(115_200)), None);
        assert!(baud_mismatch_hint(Some(9600), Some(19200)).is_some());
        assert_eq!(baud_mismatch_hint(None, Some(9600)), None);
        assert_eq!(nearest_baud(9615), 9600);
        assert_eq!(nearest_baud(117_647), 115_200);
    }

    #[test]
    fn every_standard_baud_matches_via_real_ubrr() {
        use crate::emulator::baud_from_regs;
        for b in BAUD_RATES {
            let ok = |u2x: bool| {
                let mul = if u2x { 8.0 } else { 16.0 };
                let ubrr = (CLOCK_HZ / (mul * f64::from(b)) - 1.0).round().max(0.0) as u16;
                let got = baud_from_regs(u2x, ubrr, CLOCK_HZ);
                let m = baud_matches(got, b);
                if m {
                    assert_eq!(nearest_baud(got), b);
                }
                m
            };
            // The Arduino core picks U2X when normal mode is too far off.
            assert!(ok(false) || ok(true), "{b}");
            if b <= 115_200 {
                assert!(ok(false) && ok(true), "{b}");
            }
        }
    }

    fn tmpdir(name: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("pinboard_wt_{name}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn write_text_cases() {
        let d = tmpdir("w");
        let f = d.join("a.txt");
        let fs = f.to_str().unwrap();
        write_text(fs, "one", false).unwrap();
        assert_eq!(std::fs::read_to_string(&f).unwrap(), "one");
        let e = write_text(fs, "two", false).unwrap_err();
        assert_eq!(e.kind(), std::io::ErrorKind::AlreadyExists);
        assert!(e.to_string().contains("tick Overwrite"));
        assert_eq!(std::fs::read_to_string(&f).unwrap(), "one");
        assert!(!d.join("a.txt.tmp").exists());
        write_text(fs, "two", true).unwrap();
        assert_eq!(std::fs::read_to_string(&f).unwrap(), "two");
        assert!(write_text(d.to_str().unwrap(), "x", true).is_err());
        assert!(!d.with_extension("tmp").exists());
        assert_eq!(
            write_text("  ", "x", true).unwrap_err().to_string(),
            "Enter a file path"
        );
        let g = d.join("b.txt");
        std::fs::write(d.join("b.txt.tmp"), "keep").unwrap();
        assert!(write_text(g.to_str().unwrap(), "x", true).is_err());
        assert_eq!(
            std::fs::read_to_string(d.join("b.txt.tmp")).unwrap(),
            "keep"
        );
        assert!(!g.exists());
        let _ = std::fs::remove_dir_all(&d);
    }
}
