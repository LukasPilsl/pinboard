//! Serial Plotter tab: a line chart of the numbers the sketch prints (see `plotter_data`).
//! Drawn with the egui painter; no plotting dependency.
use super::plotter_data::{
    auto_range, decimate, nice_step, nice_ticks, tick_label, PlotterData, WINDOWS,
};
use crate::ui::serial::write_text;
use crate::ui::{theme, UiCtx};
use egui::{Color32, Pos2, Rect, Shape, Stroke};

/// Eight distinct colors that read on both the dark and the light background.
pub const PALETTE: [Color32; 8] = [
    Color32::from_rgb(0x3B, 0x8E, 0xEA),
    Color32::from_rgb(0xE8, 0x74, 0x3B),
    Color32::from_rgb(0x2F, 0xB6, 0x7C),
    Color32::from_rgb(0xD6, 0x50, 0x9E),
    Color32::from_rgb(0xE0, 0xB1, 0x00),
    Color32::from_rgb(0x8A, 0x6F, 0xE8),
    Color32::from_rgb(0x20, 0xB2, 0xC8),
    Color32::from_rgb(0xE5, 0x48, 0x4D),
];

pub fn series_color(i: usize) -> Color32 {
    PALETTE[i % PALETTE.len()]
}

pub fn show(ui: &mut egui::Ui, cx: &mut UiCtx) {
    let t = theme::tokens(ui.ctx());
    let count = cx.snap.usart_count.max(1);
    let s = &mut cx.state.serial;
    s.usart = s.usart.min(count - 1);
    if !WINDOWS.contains(&s.plot_window) {
        s.plot_window = 500;
    }
    let plot = cx.serial_log.plot_mut(s.usart);
    let pu = &mut cx.state.program_ui;

    ui.horizontal_wrapped(|ui| {
        if ui
            .button(if plot.is_paused() { "Resume" } else { "Pause" })
            .clicked()
        {
            plot.set_paused(!plot.is_paused());
        }
        if ui.button("Clear").clicked() {
            plot.clear();
        }
        egui::ComboBox::from_id_salt("plot_window")
            .selected_text(format!("{} points", s.plot_window))
            .show_ui(ui, |ui| {
                for w in WINDOWS {
                    ui.selectable_value(&mut s.plot_window, w, format!("{w} points"));
                }
            });
        ui.selectable_value(&mut s.plot_time_x, false, "Samples");
        ui.selectable_value(&mut s.plot_time_x, true, "Time (s)");
        ui.checkbox(&mut s.plot_autoscale, "Autoscale");
        if !s.plot_autoscale {
            ui.add(egui::DragValue::new(&mut s.plot_y_min).prefix("min "));
            ui.add(egui::DragValue::new(&mut s.plot_y_max).prefix("max "));
        }
        ui.add(
            egui::TextEdit::singleline(&mut pu.plot_path)
                .hint_text("CSV file path")
                .desired_width(140.0),
        );
        ui.checkbox(&mut pu.plot_overwrite, "Overwrite");
        if ui.button("Export CSV").clicked() {
            let csv = plot.to_csv(s.plot_window);
            pu.serial_status = match write_text(&pu.plot_path, &csv, pu.plot_overwrite) {
                Ok(()) => format!("Saved {}", pu.plot_path),
                Err(e) => e.to_string(),
            };
        }
        if plot.overflowed {
            ui.weak("More than 16 series: new labels are ignored until Clear");
        }
        if !pu.serial_status.is_empty() {
            ui.weak(&pu.serial_status);
        }
    });

    ui.horizontal_wrapped(|ui| {
        for (i, ser) in plot.series.iter_mut().enumerate() {
            let col = if ser.visible {
                series_color(i)
            } else {
                t.text_dim
            };
            let text = egui::RichText::new(format!("\u{25A0} {}", ser.name)).color(col);
            if ui.selectable_label(false, text).clicked() {
                ser.visible = !ser.visible;
            }
        }
    });

    let range = if s.plot_autoscale || s.plot_y_min >= s.plot_y_max {
        None
    } else {
        Some((s.plot_y_min, s.plot_y_max))
    };
    chart(ui, plot, s.plot_window, s.plot_time_x, range, &t);
}

/// Draw the chart in the remaining space. `y_range` of None autoscales.
pub fn chart(
    ui: &mut egui::Ui,
    plot: &PlotterData,
    window: usize,
    time_x: bool,
    y_range: Option<(f64, f64)>,
    t: &theme::Tokens,
) {
    let size = ui.available_size().max(egui::vec2(60.0, 40.0));
    let (resp, painter) = ui.allocate_painter(size, egui::Sense::hover());
    let full = resp.rect;
    painter.rect_filled(full, 2.0, t.editor_bg);
    let area = Rect::from_min_max(
        Pos2::new(full.left() + 52.0, full.top() + 8.0),
        Pos2::new(full.right() - 8.0, full.bottom() - 20.0),
    );
    if area.width() < 20.0 || area.height() < 20.0 {
        return;
    }
    let xf = |p: &super::plotter_data::Pt| if time_x { p.t } else { p.idx as f64 };

    // X extent over visible series.
    let mut xr: Option<(f64, f64)> = None;
    for s in plot.series.iter().filter(|s| s.visible) {
        let first = plot.window_pts(s, window).next();
        let last = plot
            .window_pts(s, window)
            .last()
            .filter(|_| first.is_some());
        if let (Some(first), Some(last)) = (first, last) {
            let (a, b) = (xf(first), xf(last));
            xr = Some(match xr {
                Some((lo, hi)) => (lo.min(a), hi.max(b)),
                None => (a, b),
            });
        }
    }
    let Some((mut xlo, mut xhi)) = xr else {
        painter.text(
            full.center(),
            egui::Align2::CENTER_CENTER,
            if plot.series.is_empty() || plot.series.iter().any(|s| s.visible) {
                "No numeric data yet. Print numbers with Serial.println(); e.g. a:1,b:2"
            } else {
                "All series hidden"
            },
            egui::FontId::proportional(13.0),
            t.text_dim,
        );
        return;
    };
    if xhi - xlo < 1e-12 {
        xlo -= 0.5;
        xhi += 0.5;
    }
    let (ylo, yhi) = match y_range {
        Some(r) => r,
        None => auto_range(plot.y_extent(window)),
    };
    let sx = |x: f64| (area.left() as f64 + (x - xlo) / (xhi - xlo) * area.width() as f64) as f32;
    let sy =
        |y: f64| (area.bottom() as f64 - (y - ylo) / (yhi - ylo) * area.height() as f64) as f32;
    let clampf = |v: f32| if v.is_nan() { 0.0 } else { v.clamp(-1e6, 1e6) };

    let grid = Stroke::new(1.0, t.border);
    let font = egui::FontId::monospace(10.0);
    let ystep = nice_step(yhi - ylo, 5);
    for v in nice_ticks(ylo, yhi, 5) {
        let y = sy(v);
        painter.line_segment(
            [Pos2::new(area.left(), y), Pos2::new(area.right(), y)],
            grid,
        );
        painter.text(
            Pos2::new(area.left() - 4.0, y),
            egui::Align2::RIGHT_CENTER,
            tick_label(v, ystep),
            font.clone(),
            t.text_dim,
        );
    }
    let xstep = nice_step(xhi - xlo, 6);
    for v in nice_ticks(xlo, xhi, 6) {
        let x = sx(v);
        painter.line_segment(
            [Pos2::new(x, area.top()), Pos2::new(x, area.bottom())],
            grid,
        );
        painter.text(
            Pos2::new(x, area.bottom() + 3.0),
            egui::Align2::CENTER_TOP,
            tick_label(v, xstep),
            font.clone(),
            t.text_dim,
        );
    }
    painter.rect_stroke(area, 0.0, Stroke::new(1.0, t.border));

    let clip = painter.with_clip_rect(area);
    let cols = area.width() as usize;
    for (i, s) in plot.series.iter().enumerate().filter(|(_, s)| s.visible) {
        let pts: Vec<(f64, f64)> = plot.window_pts(s, window).map(|p| (xf(p), p.y)).collect();
        let dec = decimate(pts.iter(), cols);
        let stroke = Stroke::new(1.5, series_color(i));
        let mut run: Vec<Pos2> = Vec::new();
        for (x, y) in dec {
            if y.is_nan() {
                if run.len() > 1 {
                    clip.add(Shape::line(std::mem::take(&mut run), stroke));
                }
                run.clear();
                continue;
            }
            run.push(Pos2::new(clampf(sx(x)), clampf(sy(y))));
        }
        if run.len() > 1 {
            clip.add(Shape::line(run, stroke));
        } else if let [p] = run[..] {
            clip.circle_filled(p, 2.0, stroke.color);
        }
    }

    // Hover crosshair and values.
    if let Some(pos) = resp.hover_pos().filter(|p| area.contains(*p)) {
        let xv = xlo + (pos.x - area.left()) as f64 / area.width() as f64 * (xhi - xlo);
        painter.line_segment(
            [
                Pos2::new(pos.x, area.top()),
                Pos2::new(pos.x, area.bottom()),
            ],
            Stroke::new(1.0, t.text_dim),
        );
        let mut lines: Vec<(Color32, String)> = Vec::new();
        for (i, s) in plot.series.iter().enumerate().filter(|(_, s)| s.visible) {
            let start = plot.window_start(window);
            let lo = s.pts.partition_point(|p| p.idx < start);
            let hi = s.pts.partition_point(|p| p.idx < plot.view_end());
            let k = s.pts.partition_point(|p| xf(p) < xv).clamp(lo, hi);
            let cand = [
                k.checked_sub(1).filter(|j| *j >= lo),
                Some(k).filter(|j| *j < hi),
            ];
            let best = cand
                .into_iter()
                .flatten()
                .filter_map(|j| s.pts.get(j))
                .min_by(|a, b| (xf(a) - xv).abs().total_cmp(&(xf(b) - xv).abs()));
            if let Some(p) = best {
                lines.push((series_color(i), format!("{}: {}", s.name, p.y)));
            }
        }
        let head = if time_x {
            format!("t = {xv:.4} s")
        } else {
            format!("sample {}", xv.round())
        };
        let galleys: Vec<_> = std::iter::once((t.text, head))
            .chain(lines)
            .map(|(c, s)| painter.layout_no_wrap(s, egui::FontId::monospace(11.0), c))
            .collect();
        let w = galleys.iter().map(|g| g.size().x).fold(0.0, f32::max) + 10.0;
        let h = galleys.iter().map(|g| g.size().y).sum::<f32>() + 8.0;
        let mut origin = pos + egui::vec2(12.0, 12.0);
        if origin.x + w > area.right() {
            origin.x = pos.x - w - 12.0;
        }
        if origin.y + h > area.bottom() {
            origin.y = (area.bottom() - h).max(area.top());
        }
        painter.rect_filled(
            Rect::from_min_size(origin, egui::vec2(w, h)),
            3.0,
            t.panel_alt,
        );
        let mut y = origin.y + 4.0;
        for g in galleys {
            let hh = g.size().y;
            painter.galley(Pos2::new(origin.x + 5.0, y), g, t.text);
            y += hh;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn data(points: usize, series: usize) -> PlotterData {
        let mut d = PlotterData::default();
        let mut s = String::new();
        for i in 0..points {
            let row: Vec<String> = (0..series)
                .map(|k| format!("s{k}:{}", ((i + k * 37) as f64 * 0.05).sin() * 100.0))
                .collect();
            s.push_str(&row.join(","));
            s.push('\n');
        }
        d.feed(s.as_bytes(), 1.5);
        d
    }

    fn render(ctx: &egui::Context, d: &PlotterData, w: f32, h: f32, window: usize) {
        let raw = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(w, h))),
            ..Default::default()
        };
        let t = theme::tokens(ctx);
        let _ = ctx.run(raw, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                chart(ui, d, window, false, None, &t);
            });
        });
    }

    #[test]
    fn chart_renders_at_three_sizes_without_panic() {
        let ctx = egui::Context::default();
        let d = data(5000, 4);
        for (w, h) in [(1000.0, 400.0), (200.0, 90.0), (0.0, 0.0)] {
            render(&ctx, &d, w, h, 2000);
        }
        render(&ctx, &PlotterData::default(), 600.0, 300.0, 500);
    }

    #[test]
    fn chart_survives_extreme_and_nan_values() {
        let ctx = egui::Context::default();
        let mut d = PlotterData::default();
        d.feed(b"1e308,-1e308\nnan,5\n1,inf\n", 0.0);
        render(&ctx, &d, 400.0, 200.0, 100);
    }

    #[cfg(not(debug_assertions))]
    #[test]
    fn per_frame_cost_2000_points_8_series() {
        let ctx = egui::Context::default();
        let d = data(2000, 8);
        render(&ctx, &d, 1000.0, 400.0, 2000);
        let t = std::time::Instant::now();
        for _ in 0..100 {
            render(&ctx, &d, 1000.0, 400.0, 2000);
        }
        assert!(t.elapsed().as_secs_f64() < 1.0, "{:?}", t.elapsed());
    }
}
