//! Parse gcc-style compiler output into structured diagnostics.

use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Severity {
    Error,
    Warning,
    Note,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diagnostic {
    pub severity: Severity,
    /// File as shown to the user (relative to the sketch folder when known).
    pub file: Option<String>,
    pub line: Option<u32>,
    pub col: Option<u32>,
    pub message: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SizeInfo {
    pub program_bytes: u64,
    pub max_program_bytes: u64,
    pub data_bytes: u64,
    pub max_data_bytes: u64,
}

/// Remove ANSI escape sequences (`ESC [ ... letter`).
pub fn strip_ansi(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\u{1b}' {
            if chars.peek() == Some(&'[') {
                chars.next();
                for n in chars.by_ref() {
                    if n.is_ascii_alphabetic() {
                        break;
                    }
                }
            }
        } else {
            out.push(c);
        }
    }
    out
}

const MARKERS: [(&str, Severity); 4] = [
    (" fatal error: ", Severity::Error),
    (" error: ", Severity::Error),
    (" warning: ", Severity::Warning),
    (" note: ", Severity::Note),
];

/// Parse compiler output. `sketch_dir` relocates absolute paths below it to
/// relative ones (so a temp folder never leaks into the UI).
pub fn parse(text: &str, sketch_dir: Option<&Path>) -> Vec<Diagnostic> {
    let text = strip_ansi(text);
    let roots = relocation_roots(sketch_dir);
    let mut out = Vec::new();
    for raw in text.lines() {
        let line = raw.trim_end();
        if let Some(d) = parse_gcc_line(line, &roots) {
            out.push(d);
        } else if let Some(d) = parse_linker_line(line, &roots) {
            out.push(d);
        }
    }
    out
}

fn relocation_roots(dir: Option<&Path>) -> Vec<String> {
    let mut roots = Vec::new();
    if let Some(d) = dir {
        roots.push(d.to_string_lossy().into_owned());
        if let Ok(c) = d.canonicalize() {
            roots.push(c.to_string_lossy().into_owned());
        }
    }
    roots
}

fn relocate(path: &str, roots: &[String]) -> String {
    for r in roots {
        if let Some(rest) = path.strip_prefix(r.as_str()) {
            let rest = rest.trim_start_matches(['/', '\\']);
            if !rest.is_empty() {
                return rest.to_string();
            }
        }
    }
    path.to_string()
}

fn parse_gcc_line(line: &str, roots: &[String]) -> Option<Diagnostic> {
    let mut best: Option<(usize, usize, Severity)> = None;
    for (marker, sev) in MARKERS {
        if let Some(pos) = line.find(marker) {
            // Prefer the earliest marker; for " fatal error: " vs " error: " the
            // fatal one starts earlier, so it wins.
            if best.is_none_or(|(p, _, _)| pos < p) {
                best = Some((pos, marker.len(), sev));
            }
        }
    }
    let (pos, len, severity) = best?;
    let prefix = &line[..pos];
    let message = line[pos + len..].trim().to_string();
    let prefix = prefix.trim_end_matches(':');
    // prefix is `path:line:col`, `path:line`, or a tool name like `collect2`.
    let (rest, col) = split_num(prefix);
    let (file, line_no, col) = match col {
        Some(n1) => {
            let (rest2, n2) = split_num(rest);
            match n2 {
                Some(l) => (rest2, Some(l), Some(n1)),
                None => (rest, Some(n1), None),
            }
        }
        None => (prefix, None, None),
    };
    let looks_like_path = file.contains('/') || file.contains('\\') || file.contains('.');
    if !looks_like_path && line_no.is_none() && !file.contains(' ') && !file.is_empty() {
        // `collect2: error: ld returned 1 exit status`
        return Some(Diagnostic {
            severity,
            file: None,
            line: None,
            col: None,
            message: format!("{file}: {message}"),
        });
    }
    if file.is_empty() || file.starts_with(char::is_whitespace) {
        return None;
    }
    Some(Diagnostic {
        severity,
        file: Some(relocate(file, roots)),
        line: line_no,
        col,
        message,
    })
}

/// Split a trailing `:<digits>` off `s`.
fn split_num(s: &str) -> (&str, Option<u32>) {
    if let Some(i) = s.rfind(':') {
        let tail = &s[i + 1..];
        if !tail.is_empty() && tail.len() < 10 && tail.bytes().all(|b| b.is_ascii_digit()) {
            return (&s[..i], tail.parse().ok());
        }
    }
    (s, None)
}

fn parse_linker_line(line: &str, roots: &[String]) -> Option<Diagnostic> {
    let idx = line.find("undefined reference to")?;
    let message = line[idx..].trim().to_string();
    let head = line[..idx].trim_end().trim_end_matches(':');
    // `/path/x.o:(.text+0x10)` or `/path/x.cpp:12` -> keep the file part only.
    let file = head.split(":(").next().unwrap_or(head);
    let (file, line_no) = split_num(file);
    let file = if file.is_empty() || file.contains(' ') {
        None
    } else {
        Some(relocate(file, roots))
    };
    Some(Diagnostic {
        severity: Severity::Error,
        file,
        line: line_no,
        col: None,
        message,
    })
}

/// Extract the sketch size summary. Language independent: the CLI localizes
/// the text, so lines are recognized by their `(N%)` figure and number count.
pub fn parse_size(text: &str) -> Option<SizeInfo> {
    let text = strip_ansi(text);
    let mut prog: Option<(u64, u64)> = None;
    let mut data: Option<(u64, u64)> = None;
    for line in text.lines() {
        if !line.contains("%)") {
            continue;
        }
        let nums = numbers(line);
        match nums.len() {
            3 if prog.is_none() => prog = Some((nums[0], nums[2])),
            4 if data.is_none() => data = Some((nums[0], nums[3])),
            _ => {}
        }
    }
    let (program_bytes, max_program_bytes) = prog?;
    let (data_bytes, max_data_bytes) = data.unwrap_or((0, 0));
    Some(SizeInfo {
        program_bytes,
        max_program_bytes,
        data_bytes,
        max_data_bytes,
    })
}

fn numbers(line: &str) -> Vec<u64> {
    let mut out = Vec::new();
    let mut cur = String::new();
    for c in line.chars().chain(std::iter::once(' ')) {
        if c.is_ascii_digit() {
            cur.push(c);
        } else if !cur.is_empty() {
            if let Ok(n) = cur.parse() {
                out.push(n);
            }
            cur.clear();
        }
    }
    out
}
