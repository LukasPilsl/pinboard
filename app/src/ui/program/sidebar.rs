//! Left activity rail (Sketchbook, Examples, Boards) and its side panel.
//! Extension point: the sketchbook worker replaces `panel` bodies; the rail stays.
use super::{OpenSketch, RailTab};
use crate::toolchain::sketch;
use crate::ui::icons::{self, Icon};
use crate::ui::{panels, theme, UiCtx};

/// Scan `firmware/*/*.ino` once.
pub fn ensure_loaded(cx: &mut UiCtx) {
    if cx.state.program_ui.examples.is_none() {
        let list = sketch::pinboard_examples(&cx.data_dir.join("firmware"));
        cx.state.program_ui.examples = Some(list);
        if let Some(first) = cx
            .state
            .program_ui
            .examples
            .as_ref()
            .and_then(|l| l.first().cloned())
        {
            open_example(cx, &first);
        }
    }
}

/// Read-only editor limits: the code view lays out every line each frame, so a huge file
/// must be cut before it reaches the widget.
const MAX_EDITOR_LINES: usize = 5000;
const MAX_EDITOR_BYTES: usize = 400 * 1024;

/// Keep at most `max_lines` lines and `max_bytes` bytes of `text`, cutting on a char boundary.
/// Returns the (possibly truncated) text and the total line count of the original.
/// When truncated, the result ends with a `// ... truncated (file has M lines)` line and
/// holds at most `max_lines` lines in total (marker included).
pub fn cap_text(text: &str, max_lines: usize, max_bytes: usize) -> (String, usize) {
    let total = text.lines().count();
    if total <= max_lines && text.len() <= max_bytes {
        return (text.to_string(), total);
    }
    let marker = format!("// ... truncated (file has {total} lines)");
    // Reserve room for the marker, its line terminator and the separator before it.
    let budget_bytes = max_bytes.saturating_sub(marker.len() + 2);
    let budget_lines = max_lines.saturating_sub(1);
    let mut end = 0usize;
    for piece in text.split_inclusive('\n').take(budget_lines) {
        if end + piece.len() > budget_bytes {
            // Partial last line: cut at the largest char boundary that fits.
            let mut c = budget_bytes - end;
            while !piece.is_char_boundary(c) {
                c -= 1;
            }
            end += c;
            break;
        }
        end += piece.len();
    }
    let mut out = String::with_capacity(end + marker.len() + 2);
    out.push_str(&text[..end]);
    if !out.is_empty() && !out.ends_with('\n') {
        out.push('\n');
    }
    out.push_str(&marker);
    out.push('\n');
    (out, total)
}

fn open_example(cx: &mut UiCtx, ex: &sketch::Example) {
    let raw = sketch::read_text(&ex.ino_path).unwrap_or_else(|e| format!("// cannot read: {e}\n"));
    let (text, _total) = cap_text(&raw, MAX_EDITOR_LINES, MAX_EDITOR_BYTES);
    let n = text.lines().count().max(1);
    let w = n.to_string().len();
    let mut numbers = String::with_capacity(n * (w + 1));
    for i in 1..=n {
        numbers.push_str(&format!("{i:>w$}\n"));
    }
    cx.state.program_ui.open = Some(OpenSketch {
        name: format!("{}.ino", ex.name),
        text,
        numbers,
    });
}

pub fn rail(ui: &mut egui::Ui, cx: &mut UiCtx) {
    ui.vertical_centered(|ui| {
        ui.spacing_mut().item_spacing.y = 4.0;
        for (tab, icon, tip) in [
            (RailTab::Sketchbook, Icon::Sketchbook, "Sketchbook"),
            (RailTab::Examples, Icon::Examples, "Examples"),
            (RailTab::Boards, Icon::Boards, "Boards"),
        ] {
            let selected = cx.state.program_ui.rail == tab && cx.state.panels.side_open;
            if icons::flat_button(ui, icon, tip, selected, true).clicked() {
                // Clicking the active icon collapses the panel.
                cx.state.panels.side_open = !selected;
                cx.state.program_ui.rail = tab;
            }
        }
    });
}

pub fn panel(ui: &mut egui::Ui, cx: &mut UiCtx) {
    let t = theme::tokens(ui.ctx());
    let rail = cx.state.program_ui.rail;
    ui.label(
        egui::RichText::new(match rail {
            RailTab::Sketchbook => "SKETCHBOOK",
            RailTab::Examples => "EXAMPLES",
            RailTab::Boards => "BOARDS",
        })
        .small()
        .color(t.text_dim),
    );
    ui.add_space(4.0);
    match rail {
        RailTab::Boards => {
            ui.label("Pinboard virtual board (Uno)");
            ui.weak("Board manager arrives with the compile backend.");
        }
        RailTab::Sketchbook | RailTab::Examples => {
            if rail == RailTab::Sketchbook {
                ui.weak("Your sketches will appear here. Repo examples for now:");
            }
            let list = cx.state.program_ui.examples.clone().unwrap_or_default();
            if list.is_empty() {
                ui.weak("No firmware/*/*.ino found.");
            }
            let current = cx.state.program_ui.open.as_ref().map(|o| o.name.clone());
            egui::ScrollArea::vertical()
                .max_height((ui.available_height() - 140.0).max(80.0))
                .show(ui, |ui| {
                    for ex in &list {
                        let name = format!("{}.ino", ex.name);
                        let sel = current.as_deref() == Some(name.as_str());
                        if ui.selectable_label(sel, &ex.name).clicked() {
                            open_example(cx, ex);
                        }
                    }
                });
        }
    }
    ui.separator();
    // The loaded-program info that used to live in the right "Program" panel.
    panels::code_placeholder(ui, cx);
}

#[cfg(test)]
mod tests {
    use super::cap_text;

    const LIMIT_LINES: usize = 5000;
    const LIMIT_BYTES: usize = 400 * 1024;

    #[test]
    fn one_megabyte_file_is_capped() {
        let text = "int x = 1; // some code\n".repeat(45_000); // ~1.1 MB
        let (out, total) = cap_text(&text, LIMIT_LINES, LIMIT_BYTES);
        assert_eq!(total, 45_000);
        assert!(out.lines().count() <= LIMIT_LINES);
        assert!(out.len() <= LIMIT_BYTES);
        assert!(out.ends_with("// ... truncated (file has 45000 lines)\n"));
    }

    #[test]
    fn long_lines_are_capped_by_bytes() {
        let text = "a".repeat(1_000_000);
        let (out, total) = cap_text(&text, LIMIT_LINES, LIMIT_BYTES);
        assert_eq!(total, 1);
        assert!(out.len() <= LIMIT_BYTES);
        assert!(out.ends_with("// ... truncated (file has 1 lines)\n"));
    }

    #[test]
    fn short_file_is_unchanged() {
        let text = "void setup() {}\nvoid loop() {}\n";
        let (out, total) = cap_text(text, LIMIT_LINES, LIMIT_BYTES);
        assert_eq!(out, text);
        assert_eq!(total, 2);
    }

    #[test]
    fn file_exactly_at_line_limit_is_unchanged() {
        let text = "x\n".repeat(LIMIT_LINES);
        let (out, total) = cap_text(&text, LIMIT_LINES, LIMIT_BYTES);
        assert_eq!(out, text);
        assert_eq!(total, LIMIT_LINES);
    }

    #[test]
    fn multibyte_boundary_is_never_split() {
        // Each '€' is 3 bytes; the budget lands inside a character for most sizes.
        let text = "€".repeat(200_000);
        for max_bytes in [1000usize, 1001, 1002, 1003, 1010] {
            let (out, total) = cap_text(&text, LIMIT_LINES, max_bytes);
            assert_eq!(total, 1);
            assert!(out.len() <= max_bytes);
            assert!(out.ends_with("// ... truncated (file has 1 lines)\n"));
            let body = out.split("// ... truncated").next().unwrap();
            assert!(body.chars().all(|c| c == '€' || c == '\n'));
        }
    }

    #[test]
    fn crlf_lines_are_counted_correctly() {
        let text = "a\r\nb\r\nc\r\n";
        let (out, total) = cap_text(text, LIMIT_LINES, LIMIT_BYTES);
        assert_eq!(total, 3);
        assert_eq!(out, text);

        let big = "x\r\n".repeat(10);
        let (out, total) = cap_text(&big, 3, LIMIT_BYTES);
        assert_eq!(total, 10);
        assert_eq!(out.lines().count(), 3);
        assert!(out.starts_with("x\r\nx\r\n"));
        assert!(out.ends_with("// ... truncated (file has 10 lines)\n"));
    }

    #[test]
    fn empty_text() {
        let (out, total) = cap_text("", LIMIT_LINES, LIMIT_BYTES);
        assert_eq!(out, "");
        assert_eq!(total, 0);
    }
}
