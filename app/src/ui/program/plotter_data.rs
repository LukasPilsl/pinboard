//! Serial Plotter data: incremental line parser, bounded series buffers, decimation, axis
//! ticks and CSV export. Pure (no egui) and panic-free on any byte input.
use std::collections::VecDeque;
use std::fmt::Write as _;

/// Series kept; names beyond this are dropped.
pub const MAX_SERIES: usize = 16;
/// Points stored per series (the largest window).
pub const MAX_POINTS: usize = 2000;
/// Longest partial line kept; a longer run is discarded up to the next newline.
const MAX_PARTIAL: usize = 4096;
/// Window sizes offered in the UI ("points shown").
pub const WINDOWS: [usize; 4] = [100, 500, 1000, 2000];

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pt {
    /// Sample (line) counter.
    pub idx: u64,
    /// Simulated time in seconds.
    pub t: f64,
    /// Value; NaN for `nan`/`inf` tokens (drawn as a gap).
    pub y: f64,
}

#[derive(Debug, Clone)]
pub struct Series {
    pub name: String,
    pub visible: bool,
    pub pts: VecDeque<Pt>,
}

#[derive(Debug, Clone, Default)]
pub struct PlotterData {
    pub series: Vec<Series>,
    partial: Vec<u8>,
    skipping: bool,
    next_idx: u64,
    /// While paused the view (window, extent, drawing, CSV) stops at `frozen_at`; data keeps
    /// arriving and shows after Resume.
    frozen_at: Option<u64>,
    /// A label arrived while [`MAX_SERIES`] series existed (until `clear`).
    pub overflowed: bool,
}

/// Parse one line into `(label, value)` tokens. Separators: comma, space, tab. A token
/// `label:value` is labeled; non-numeric tokens are skipped. Non-finite values become NaN.
pub fn parse_line(line: &str) -> Vec<(Option<String>, f64)> {
    let mut out = Vec::new();
    for tok in line.split(|c: char| c == ',' || c.is_whitespace()) {
        if tok.is_empty() {
            continue;
        }
        let (label, val) = match tok.rfind(':') {
            Some(p) if p > 0 => (Some(&tok[..p]), &tok[p + 1..]),
            _ => (None, tok),
        };
        if let Ok(v) = val.parse::<f64>() {
            let v = if v.is_finite() { v } else { f64::NAN };
            out.push((label.map(str::to_owned), v));
        }
    }
    out
}

impl PlotterData {
    pub fn clear(&mut self) {
        self.series.clear();
        self.partial.clear();
        self.skipping = false;
        self.next_idx = 0;
        self.frozen_at = None;
        self.overflowed = false;
    }

    pub fn is_paused(&self) -> bool {
        self.frozen_at.is_some()
    }

    /// Freeze or unfreeze the view; data is ingested either way.
    pub fn set_paused(&mut self, paused: bool) {
        self.frozen_at = if paused { Some(self.next_idx) } else { None };
    }

    /// One past the newest sample shown (the frozen length while paused).
    pub fn view_end(&self) -> u64 {
        self.frozen_at.unwrap_or(self.next_idx)
    }

    /// Feed received bytes. `sim_time_s` is the simulated time of the newest byte.
    pub fn feed(&mut self, bytes: &[u8], sim_time_s: f64) {
        for &b in bytes {
            if b == b'\n' {
                if !self.skipping {
                    let line = String::from_utf8_lossy(&self.partial).into_owned();
                    self.push_line(&line, sim_time_s);
                }
                self.partial.clear();
                self.skipping = false;
            } else if !self.skipping {
                if self.partial.len() >= MAX_PARTIAL {
                    self.partial.clear();
                    self.skipping = true;
                } else {
                    self.partial.push(b);
                }
            }
        }
    }

    fn series_index(&mut self, name: &str) -> Option<usize> {
        if let Some(i) = self.series.iter().position(|s| s.name == name) {
            return Some(i);
        }
        if self.series.len() >= MAX_SERIES {
            self.overflowed = true;
            return None;
        }
        self.series.push(Series {
            name: name.to_owned(),
            visible: true,
            pts: VecDeque::new(),
        });
        Some(self.series.len() - 1)
    }

    fn push_line(&mut self, line: &str, t: f64) {
        let toks = parse_line(line);
        if toks.is_empty() {
            return;
        }
        let idx = self.next_idx;
        self.next_idx += 1;
        // Last value wins for a label repeated in one line.
        let mut seen: Vec<usize> = Vec::new();
        for (pos, (label, y)) in toks.into_iter().enumerate() {
            let name = label.unwrap_or_else(|| format!("Value {}", pos + 1));
            let Some(i) = self.series_index(&name) else {
                continue;
            };
            let pts = &mut self.series[i].pts;
            if seen.contains(&i) {
                if let Some(p) = pts.back_mut() {
                    p.y = y;
                }
                continue;
            }
            seen.push(i);
            pts.push_back(Pt { idx, t, y });
            while pts.len() > MAX_POINTS {
                pts.pop_front();
            }
        }
    }

    /// Smallest sample index shown for a window of `window` points.
    pub fn window_start(&self, window: usize) -> u64 {
        self.view_end().saturating_sub(window as u64)
    }

    /// Points of a series inside the window.
    pub fn window_pts<'a>(&'a self, s: &'a Series, window: usize) -> impl Iterator<Item = &'a Pt> {
        let start = self.window_start(window);
        let end = self.view_end();
        let skip = s.pts.partition_point(|p| p.idx < start);
        s.pts.iter().skip(skip).take_while(move |p| p.idx < end)
    }

    /// Min and max of finite values of visible series in the window.
    pub fn y_extent(&self, window: usize) -> Option<(f64, f64)> {
        let mut r: Option<(f64, f64)> = None;
        for s in self.series.iter().filter(|s| s.visible) {
            for p in self.window_pts(s, window).filter(|p| p.y.is_finite()) {
                r = Some(match r {
                    Some((lo, hi)) => (lo.min(p.y), hi.max(p.y)),
                    None => (p.y, p.y),
                });
            }
        }
        r
    }

    /// CSV of the visible window: `sample,time_s,<series...>`; empty cells where a series has
    /// no value for a sample.
    pub fn to_csv(&self, window: usize) -> String {
        let mut out = String::from("sample,time_s");
        for s in &self.series {
            out.push(',');
            out.push_str(&s.name);
        }
        out.push('\n');
        let start = self.window_start(window);
        let mut cursors: Vec<usize> = self
            .series
            .iter()
            .map(|s| s.pts.partition_point(|p| p.idx < start))
            .collect();
        for idx in start..self.view_end() {
            let mut cells: Vec<Option<Pt>> = Vec::with_capacity(self.series.len());
            for (s, c) in self.series.iter().zip(cursors.iter_mut()) {
                match s.pts.get(*c) {
                    Some(p) if p.idx == idx => {
                        *c += 1;
                        cells.push(Some(*p));
                    }
                    _ => cells.push(None),
                }
            }
            let Some(t) = cells.iter().flatten().map(|p| p.t).next() else {
                continue;
            };
            let _ = write!(out, "{idx},{t:.6}");
            for c in cells {
                out.push(',');
                if let Some(p) = c {
                    let _ = write!(out, "{}", p.y);
                }
            }
            out.push('\n');
        }
        out
    }
}

/// Reduce `pts` (x ascending) to at most about `2 * columns` points, keeping the min and max
/// of every pixel column in time order. Short inputs pass through unchanged (NaN gaps kept).
pub fn decimate<'a>(
    pts: impl ExactSizeIterator<Item = &'a (f64, f64)>,
    columns: usize,
) -> Vec<(f64, f64)> {
    let n = pts.len();
    let columns = columns.max(1);
    if n <= columns * 2 {
        return pts.copied().collect();
    }
    let mut out = Vec::with_capacity(columns * 2 + 2);
    type Bucket = (usize, (f64, f64), (f64, f64));
    let mut cur: Option<Bucket> = None;
    let flush = |out: &mut Vec<(f64, f64)>, c: Bucket| {
        let (_, lo, hi) = c;
        if lo.0 <= hi.0 {
            out.push(lo);
            if hi != lo {
                out.push(hi);
            }
        } else {
            out.push(hi);
            out.push(lo);
        }
    };
    for (i, &p) in pts.enumerate() {
        if p.1.is_nan() {
            continue;
        }
        let b = i * columns / n;
        match &mut cur {
            Some((cb, lo, hi)) if *cb == b => {
                if p.1 < lo.1 {
                    *lo = p;
                }
                if p.1 > hi.1 {
                    *hi = p;
                }
            }
            _ => {
                if let Some(c) = cur.take() {
                    flush(&mut out, c);
                }
                cur = Some((b, p, p));
            }
        }
    }
    if let Some(c) = cur {
        flush(&mut out, c);
    }
    out
}

/// A "nice" step (1, 2 or 5 times a power of ten) giving about `target` ticks over `span`.
pub fn nice_step(span: f64, target: usize) -> f64 {
    if !span.is_finite() || span <= 0.0 || target == 0 {
        return 1.0;
    }
    let raw = span / target as f64;
    let mag = 10f64.powf(raw.log10().floor());
    let f = raw / mag;
    let m = if f < 1.5 {
        1.0
    } else if f < 3.5 {
        2.0
    } else if f < 7.5 {
        5.0
    } else {
        10.0
    };
    m * mag
}

/// Tick positions inside `[lo, hi]` (about `target`, at most ~2x).
pub fn nice_ticks(lo: f64, hi: f64, target: usize) -> Vec<f64> {
    if !(lo.is_finite() && hi.is_finite()) || hi <= lo {
        return Vec::new();
    }
    let step = nice_step(hi - lo, target);
    let first = (lo / step).ceil();
    let last = (hi / step).floor();
    if !(first.is_finite() && last.is_finite()) || last - first > 1000.0 {
        return Vec::new();
    }
    (first as i64..=last as i64)
        .map(|k| k as f64 * step)
        .collect()
}

/// Auto-scale range for an extent: padded by 5 percent; a constant or missing series gets a
/// sensible span.
pub fn auto_range(extent: Option<(f64, f64)>) -> (f64, f64) {
    match extent {
        None => (0.0, 1.0),
        Some((lo, hi)) if hi - lo > 0.0 && (hi - lo).is_finite() => {
            let pad = (hi - lo) * 0.05;
            (lo - pad, hi + pad)
        }
        Some((lo, _)) => {
            let pad = if lo == 0.0 { 1.0 } else { lo.abs() * 0.1 };
            (lo - pad, lo + pad)
        }
    }
}

/// Label for a tick: enough decimals for `step`, scientific for huge or tiny values.
pub fn tick_label(v: f64, step: f64) -> String {
    if v == 0.0 {
        return "0".into();
    }
    let a = v.abs();
    if !(1e-4..1e9).contains(&a) {
        return format!("{v:.2e}");
    }
    let dec = if step >= 1.0 {
        0
    } else {
        (-step.log10().floor()) as usize
    };
    format!("{v:.*}", dec.min(10))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fed(s: &str) -> PlotterData {
        let mut d = PlotterData::default();
        d.feed(s.as_bytes(), 1.0);
        d
    }

    fn ys(d: &PlotterData, i: usize) -> Vec<f64> {
        d.series[i].pts.iter().map(|p| p.y).collect()
    }

    #[test]
    fn unlabeled_formats() {
        for (inp, n) in [
            ("1,2,3\n", 3),
            ("1 2 3\n", 3),
            ("1\t2\t3\n", 3),
            ("5\n", 1),
            ("1, 2\r\n", 2),
        ] {
            let d = fed(inp);
            assert_eq!(d.series.len(), n, "{inp:?}");
        }
        let d = fed("1,2,3\r\n");
        assert_eq!(d.series[0].name, "Value 1");
        assert_eq!(d.series[2].name, "Value 3");
        assert_eq!(ys(&d, 2), [3.0]);
    }

    #[test]
    fn labeled_and_mixed() {
        let d = fed("temp:23.5, hum:40\n");
        assert_eq!(d.series[0].name, "temp");
        assert_eq!(d.series[1].name, "hum");
        assert_eq!(ys(&d, 1), [40.0]);
        let d = fed("a:1 7 b:2\n");
        let names: Vec<&str> = d.series.iter().map(|s| s.name.as_str()).collect();
        assert_eq!(names, ["a", "Value 2", "b"]);
    }

    #[test]
    fn duplicate_labels_last_wins() {
        let d = fed("a:1,a:2\n");
        assert_eq!(d.series.len(), 1);
        assert_eq!(ys(&d, 0), [2.0]);
    }

    #[test]
    fn partial_lines_across_feeds() {
        let mut d = PlotterData::default();
        d.feed(b"1,", 0.0);
        d.feed(b"2\n3", 0.0);
        assert_eq!(d.series[0].pts.len(), 1);
        d.feed(b",4\n", 0.0);
        assert_eq!(ys(&d, 0), [1.0, 3.0]);
        assert_eq!(ys(&d, 1), [2.0, 4.0]);
    }

    #[test]
    fn junk_and_special_values() {
        let d = fed("hello world\n\n\u{1F600}\u{FFFD} 3\n");
        assert_eq!(d.series.len(), 1);
        let d = fed("-5 1e3 -2.5e-2 nan inf -inf 1e308\n");
        assert_eq!(d.series.len(), 7);
        assert_eq!(ys(&d, 0), [-5.0]);
        assert_eq!(ys(&d, 1), [1000.0]);
        assert!(ys(&d, 3)[0].is_nan() && ys(&d, 4)[0].is_nan());
        let mut d = PlotterData::default();
        d.feed(&[0xFF, 0xFE, b'1', 0, b'\n', 0x80], 0.0);
    }

    #[test]
    fn series_and_window_caps() {
        let line: String = (0..40).map(|i| format!("{i} ")).collect();
        let d = fed(&format!("{line}\n"));
        assert_eq!(d.series.len(), MAX_SERIES);
        let mut d = PlotterData::default();
        for i in 0..MAX_POINTS + 50 {
            d.feed(format!("{i}\n").as_bytes(), 0.0);
        }
        assert_eq!(d.series[0].pts.len(), MAX_POINTS);
        assert_eq!(d.series[0].pts[0].y, 50.0);
        assert_eq!(d.window_pts(&d.series[0], 100).count(), 100);
    }

    #[test]
    fn overlong_line_is_dropped_and_recovers() {
        let mut d = PlotterData::default();
        d.feed(&vec![b'1'; MAX_PARTIAL * 3], 0.0);
        d.feed(b"\n2\n", 0.0);
        assert_eq!(ys(&d, 0), [2.0]);
    }

    #[test]
    fn throughput_one_megabyte() {
        let mut d = PlotterData::default();
        let chunk = "12.5,-3,a:4\n".repeat(1000);
        let t = std::time::Instant::now();
        for _ in 0..90 {
            d.feed(chunk.as_bytes(), 0.0);
        }
        assert!(t.elapsed().as_secs_f64() < 5.0);
        assert!(d.series.iter().all(|s| s.pts.len() <= MAX_POINTS));
    }

    #[test]
    fn pause_freezes_view_and_clear_resets() {
        let mut d = fed("1\n");
        d.set_paused(true);
        d.feed(b"2\n", 0.0);
        assert_eq!(d.window_pts(&d.series[0], 100).count(), 1);
        d.clear();
        assert!(d.series.is_empty());
        assert!(!d.is_paused());
    }

    #[test]
    fn data_fed_while_paused_appears_after_resume() {
        let mut d = fed("1\n");
        d.set_paused(true);
        d.feed(b"2\n3\n", 0.0);
        let frozen = d.to_csv(100);
        assert_eq!(d.y_extent(100), Some((1.0, 1.0)));
        assert_eq!(d.window_pts(&d.series[0], 100).count(), 1);
        assert_eq!(
            frozen.lines().count(),
            2,
            "CSV exports the visible (frozen) view"
        );
        d.set_paused(false);
        assert_eq!(ys(&d, 0), [1.0, 2.0, 3.0]);
        assert_eq!(d.to_csv(100).lines().count(), 4);
    }

    #[test]
    fn half_line_across_pause_is_kept() {
        let mut d = fed("1\n4");
        d.set_paused(true);
        d.feed(b"2", 0.0);
        d.set_paused(false);
        d.feed(b"\n", 0.0);
        assert_eq!(ys(&d, 0), [1.0, 42.0]);
    }

    #[test]
    fn overflow_flag_set_beyond_max_series() {
        let mut d = PlotterData::default();
        let line: String = (0..=MAX_SERIES).map(|i| format!("s{i}:1,")).collect();
        d.feed(format!("{line}\n").as_bytes(), 0.0);
        assert_eq!(d.series.len(), MAX_SERIES);
        assert!(d.overflowed);
        d.clear();
        assert!(!d.overflowed);
    }

    #[test]
    fn decimation_keeps_extremes() {
        let pts: Vec<(f64, f64)> = (0..10_000)
            .map(|i| {
                let y = match i {
                    4321 => 99.0,
                    7777 => -99.0,
                    _ => 0.0,
                };
                (i as f64, y)
            })
            .collect();
        let out = decimate(pts.iter(), 100);
        assert!(out.len() <= 202);
        assert!(out.iter().any(|p| p.1 == 99.0));
        assert!(out.iter().any(|p| p.1 == -99.0));
        assert!(out.windows(2).all(|w| w[0].0 <= w[1].0));
        let few: Vec<(f64, f64)> = vec![(0.0, 1.0), (1.0, f64::NAN)];
        assert_eq!(decimate(few.iter(), 100).len(), 2);
    }

    #[test]
    fn ticks_and_ranges() {
        let t = nice_ticks(0.0, 1.0, 5);
        assert_eq!(t.len(), 6);
        assert_eq!(t[0], 0.0);
        assert_eq!(t[5], 1.0);
        let t = nice_ticks(-5.0, 5.0, 5);
        assert!(t.contains(&0.0) && t.len() <= 11);
        assert!(!nice_ticks(1e6, 1e6 + 1.0, 5).is_empty());
        assert!(nice_ticks(f64::NAN, 1.0, 5).is_empty());
        assert_eq!(auto_range(None), (0.0, 1.0));
        let (lo, hi) = auto_range(Some((3.0, 3.0)));
        assert!(lo < 3.0 && hi > 3.0);
        let (lo, hi) = auto_range(Some((0.0, 0.0)));
        assert!(lo < hi);
        let d = fed("nan\n");
        assert_eq!(auto_range(d.y_extent(100)), (0.0, 1.0));
        assert_eq!(tick_label(0.5, 0.1), "0.5");
        assert_eq!(tick_label(20.0, 10.0), "20");
    }

    #[test]
    fn legend_toggle_excludes_series_from_extent() {
        let mut d = fed("1,100\n2,200\n");
        assert_eq!(d.y_extent(100), Some((1.0, 200.0)));
        d.series[1].visible = false;
        assert_eq!(d.y_extent(100), Some((1.0, 2.0)));
    }

    #[test]
    fn csv_export() {
        let mut d = PlotterData::default();
        d.feed(b"a:1,b:2\na:3\n", 0.5);
        assert_eq!(
            d.to_csv(100),
            "sample,time_s,a,b\n0,0.500000,1,2\n1,0.500000,3,\n"
        );
    }
}
