//! Converts the official Arduino Eagle `.brd` designs into `BoardArt` (see `pinboard_core::art`).
//!
//! Source designs: Arduino UNO-TH_Rev3e.brd and MEGA2560_Rev3e.brd, CC BY-SA 4.0 (NOTICE-art.md).
//! Output is deterministic: no hash maps in output paths, coordinates rounded to 0.001 mm.
pub mod xml;

use pinboard_core::art::{
    arc_points, ArtLabel, ArtLayer, ArtPart, BoardArt, ColorRole, LayerKind, PartKind, Shape,
};
use std::collections::HashMap;
use xml::Node;

pub const LICENSE: &str = "CC BY-SA 4.0";

fn r3(v: f64) -> f64 {
    (v * 1000.0).round() / 1000.0 + 0.0
}

/// Eagle rotation string: (mirrored, degrees counter-clockwise).
fn parse_rot(s: Option<&str>) -> (bool, f64) {
    let Some(s) = s else { return (false, 0.0) };
    let mirrored = s.contains('M');
    let deg = s
        .trim_start_matches(['S', 'M'])
        .trim_start_matches('R')
        .parse()
        .unwrap_or(0.0);
    (mirrored, deg)
}

/// Eagle (Y-up) points of a wire, arcs flattened.
fn wire_points(w: &Node) -> Vec<[f64; 2]> {
    let (x1, y1) = (w.num("x1").unwrap_or(0.0), w.num("y1").unwrap_or(0.0));
    let (x2, y2) = (w.num("x2").unwrap_or(0.0), w.num("y2").unwrap_or(0.0));
    let curve = w.num("curve").unwrap_or(0.0);
    if curve.abs() < 0.01 {
        return vec![[x1, y1], [x2, y2]];
    }
    let (dx, dy) = (x2 - x1, y2 - y1);
    let c = dx.hypot(dy);
    if c < 1e-9 {
        return vec![[x1, y1]];
    }
    let (nx, ny) = (-dy / c, dx / c);
    let d = (c / 2.0) / (curve.to_radians() / 2.0).tan();
    let (cx, cy) = ((x1 + x2) / 2.0 + nx * d, (y1 + y2) / 2.0 + ny * d);
    let r = (x1 - cx).hypot(y1 - cy);
    let a1 = (y1 - cy).atan2(x1 - cx).to_degrees();
    // Y-up plane, positive curve is counter-clockwise: reuse the Y-down helper with negated Y.
    arc_points(cx, -cy, r, -a1, -curve)
        .into_iter()
        .map(|p| [p[0], -p[1]])
        .collect()
}

#[derive(Clone, Copy)]
struct Xf {
    x: f64,
    y: f64,
    cos: f64,
    sin: f64,
    h: f64,
}

impl Xf {
    fn new(x: f64, y: f64, deg: f64, h: f64) -> Xf {
        let a = deg.to_radians();
        Xf {
            x,
            y,
            cos: a.cos(),
            sin: a.sin(),
            h,
        }
    }

    /// Local Eagle point to board coordinates (Y flipped, rounded).
    fn pt(&self, lx: f64, ly: f64) -> [f64; 2] {
        let wx = self.x + lx * self.cos - ly * self.sin;
        let wy = self.y + lx * self.sin + ly * self.cos;
        [r3(wx), r3(self.h - wy)]
    }
}

struct Pkg<'a>(&'a Node);

fn is_body_layer(l: Option<f64>) -> bool {
    matches!(l.map(|v| v as i32), Some(21) | Some(51))
}

impl Pkg<'_> {
    /// Local bbox of tPlace/tDocu geometry (arcs flattened); `None` if the package has none.
    fn body_bbox(&self) -> Option<[f64; 4]> {
        let mut pts: Vec<[f64; 2]> = Vec::new();
        for n in &self.0.children {
            if !is_body_layer(n.num("layer")) {
                continue;
            }
            match n.name.as_str() {
                "wire" => pts.extend(wire_points(n)),
                "circle" => {
                    let (x, y, r) = (
                        n.num("x").unwrap_or(0.0),
                        n.num("y").unwrap_or(0.0),
                        n.num("radius").unwrap_or(0.0),
                    );
                    pts.extend([[x - r, y - r], [x + r, y + r]]);
                }
                "rectangle" => pts.extend([
                    [n.num("x1").unwrap_or(0.0), n.num("y1").unwrap_or(0.0)],
                    [n.num("x2").unwrap_or(0.0), n.num("y2").unwrap_or(0.0)],
                ]),
                "polygon" => {
                    for v in n.kids("vertex") {
                        pts.push([v.num("x").unwrap_or(0.0), v.num("y").unwrap_or(0.0)]);
                    }
                }
                _ => {}
            }
        }
        bbox_of(&pts)
    }

    fn pad_bbox(&self) -> Option<[f64; 4]> {
        let mut pts: Vec<[f64; 2]> = Vec::new();
        for n in &self.0.children {
            let (x, y) = (n.num("x").unwrap_or(0.0), n.num("y").unwrap_or(0.0));
            match n.name.as_str() {
                "pad" => {
                    let r = pad_radius(n);
                    pts.extend([[x - r, y - r], [x + r, y + r]]);
                }
                "smd" => {
                    let r = n.num("dx").unwrap_or(0.0).max(n.num("dy").unwrap_or(0.0)) / 2.0;
                    pts.extend([[x - r, y - r], [x + r, y + r]]);
                }
                _ => {}
            }
        }
        bbox_of(&pts)
    }
}

fn pad_radius(pad: &Node) -> f64 {
    let drill = pad.num("drill").unwrap_or(0.8);
    pad.num("diameter").unwrap_or(drill * 1.8) / 2.0
}

fn bbox_of(pts: &[[f64; 2]]) -> Option<[f64; 4]> {
    if pts.is_empty() {
        return None;
    }
    let mut b = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
    for p in pts {
        b = [
            b[0].min(p[0]),
            b[1].min(p[1]),
            b[2].max(p[0]),
            b[3].max(p[1]),
        ];
    }
    Some(b)
}

/// Heuristic part kind from the real Eagle names (checked against both designs).
pub fn classify(name: &str, value: &str, package: &str, library: &str) -> PartKind {
    let (n, v, p) = (
        name.to_ascii_uppercase(),
        value.to_ascii_uppercase(),
        package.to_ascii_uppercase(),
    );
    if v.starts_with("ATMEGA") || p.starts_with("TQFP") || p.starts_with("DIL") || p == "MLF32" {
        PartKind::Mcu
    } else if p == "PN61729" || v.contains("USB") {
        PartKind::UsbConnector
    } else if p.starts_with("POWERSUPPLY") {
        PartKind::DcJack
    } else if n == "RESET" || p == "TS42" {
        PartKind::ResetButton
    } else if p == "QS" || p == "RESONATOR" {
        PartKind::Crystal
    } else if library == "led" || p.contains("LED") {
        PartKind::Led
    } else if p.starts_with("1X") || p.starts_with("2X") {
        PartKind::Header
    } else if p.starts_with("SOT223") || p.starts_with("LINEAR_SOT223") {
        PartKind::Regulator
    } else if p.starts_with("C0603") || p.starts_with("PANASONIC") || p == "CT/CN0603" {
        PartKind::Capacitor
    } else if p.starts_with("R0603") || p == "CAY16" {
        PartKind::Resistor
    } else {
        PartKind::Other
    }
}

fn led_color(value: &str) -> ColorRole {
    match value.to_ascii_lowercase().as_str() {
        "green" => ColorRole::LedGreen,
        "red" => ColorRole::LedRed,
        _ => ColorRole::LedYellow,
    }
}

fn part_shapes(kind: PartKind, value: &str, package: &str, b: [f64; 4]) -> Vec<Shape> {
    let (w, h) = (b[2] - b[0], b[3] - b[1]);
    let (cx, cy) = ((b[0] + b[2]) / 2.0, (b[1] + b[3]) / 2.0);
    let rr = |radius: f64, color| Shape::RoundedRect {
        x0: b[0],
        y0: b[1],
        x1: b[2],
        y1: b[3],
        radius: r3(radius.min(w.min(h) / 2.0)),
        color,
    };
    match kind {
        PartKind::Mcu => vec![rr(0.3, ColorRole::ChipBlack)],
        PartKind::UsbConnector => vec![rr(0.4, ColorRole::Metal)],
        PartKind::DcJack => vec![rr(0.4, ColorRole::ConnectorBlack)],
        PartKind::ResetButton => vec![
            rr(0.5, ColorRole::Metal),
            Shape::Circle {
                x: r3(cx),
                y: r3(cy),
                r: r3(w.min(h) * 0.3),
                color: ColorRole::ChipBlack,
            },
        ],
        PartKind::Crystal => vec![rr(w.min(h) / 2.0, ColorRole::Metal)],
        PartKind::Led => vec![rr(0.2, led_color(value))],
        PartKind::Capacitor if package.to_ascii_uppercase().starts_with("PANASONIC") => {
            vec![rr(w.min(h) / 2.0, ColorRole::Metal)]
        }
        PartKind::Capacitor => vec![rr(0.1, ColorRole::CapacitorTan)],
        PartKind::Resistor => vec![rr(0.1, ColorRole::ResistorBody)],
        PartKind::Header => vec![rr(0.1, ColorRole::ConnectorBlack)],
        PartKind::Regulator | PartKind::Other => vec![rr(0.2, ColorRole::ChipBlack)],
    }
}

/// Brand filter for silkscreen text: Arduino's name, URLs, the trademark sign and the origin
/// marking are not drawn (decision D1, see docs/legal-audit.md B4). `None` drops the label; the
/// bare model word `UNO` becomes the neutral designation `UNO R3`. `board-art`'s tests assert that
/// no brand string reaches `art.json`, so a new one cannot come back unnoticed.
fn brand_free(text: &str) -> Option<String> {
    let t = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let up = t.to_ascii_uppercase();
    // Same rules as the art.json matcher in tests/brand_free.rs: substrings for the name, URL and
    // origin marking, and `TM` as a whole word (case-insensitive) anywhere in the label.
    let dropped = up.contains("ARDUINO")
        || up.contains("WWW.")
        || up.contains("MADE IN")
        || up.contains("ITALY")
        || t.split(|c: char| !c.is_alphanumeric())
            .any(|w| w.eq_ignore_ascii_case("TM"));
    if dropped {
        None
    } else if up == "UNO" {
        Some("UNO R3".to_string())
    } else {
        Some(text.to_string())
    }
}

fn skip_element(name: &str, package: &str) -> bool {
    matches!(package, "FIDUCIA-MOUNT" | "SJ" | "TP-SP" | "FRAME") || name == "ORIGIN"
}

/// Closed outline from the layer-20 wires of `<plain>`, Eagle coordinates.
fn outline(plain: &Node) -> Result<Vec<[f64; 2]>, String> {
    let mut segs: Vec<Vec<[f64; 2]>> = plain
        .kids("wire")
        .filter(|w| w.num("layer") == Some(20.0))
        .map(wire_points)
        .collect();
    if segs.is_empty() {
        return Err("no Dimension (layer 20) wires".into());
    }
    let near = |a: [f64; 2], b: [f64; 2]| (a[0] - b[0]).abs() < 1e-3 && (a[1] - b[1]).abs() < 1e-3;
    let mut poly = segs.remove(0);
    while !segs.is_empty() {
        let end = *poly.last().unwrap_or(&[0.0, 0.0]);
        let Some(i) = segs
            .iter()
            .position(|s| near(s[0], end) || near(s[s.len() - 1], end))
        else {
            return Err(format!("outline not closed, {} wires left", segs.len()));
        };
        let mut s = segs.remove(i);
        if !near(s[0], end) {
            s.reverse();
        }
        poly.extend(s.into_iter().skip(1));
    }
    if poly.len() > 1 && near(poly[0], poly[poly.len() - 1]) {
        poly.pop();
    }
    Ok(poly)
}

/// Generate the art for `which` ("uno" or "mega2560") from the text of its `.brd`.
pub fn generate(brd: &str, which: &str) -> Result<BoardArt, String> {
    let (title, file) = match which {
        "uno" => ("UNO R3", "UNO-TH_Rev3e.brd"),
        "mega2560" => ("MEGA 2560 R3", "MEGA2560_Rev3e.brd"),
        o => return Err(format!("unknown board {o}, expected uno or mega2560")),
    };
    let root = xml::parse(brd)?;
    let board = root
        .child("drawing")
        .and_then(|d| d.child("board"))
        .ok_or("no <drawing><board>")?;
    let plain = board.child("plain").ok_or("no <plain>")?;
    let ol = outline(plain)?;
    let w = ol.iter().map(|p| p[0]).fold(f64::MIN, f64::max);
    let h = ol.iter().map(|p| p[1]).fold(f64::MIN, f64::max);
    let flip = |p: &[f64; 2]| [r3(p[0]), r3(h - p[1])];

    // Package lookup by (library, package).
    let mut pkgs: HashMap<(String, String), &Node> = HashMap::new();
    for lib in board
        .child("libraries")
        .into_iter()
        .flat_map(|l| l.kids("library"))
    {
        for p in lib
            .child("packages")
            .into_iter()
            .flat_map(|p| p.kids("package"))
        {
            pkgs.insert(
                (
                    lib.attr("name").unwrap_or("").to_string(),
                    p.attr("name").unwrap_or("").to_string(),
                ),
                p,
            );
        }
    }

    // BoardFill: outline, mounting holes.
    let mut fill = vec![Shape::Polygon {
        points: ol.iter().map(flip).collect(),
        color: ColorRole::PcbTeal,
    }];
    let mut holes = Vec::new();
    for hole in plain.kids("hole") {
        let (x, y, d) = (
            hole.num("x").unwrap_or(0.0),
            hole.num("y").unwrap_or(0.0),
            hole.num("drill").unwrap_or(3.2),
        );
        let c = flip(&[x, y]);
        fill.push(Shape::Circle {
            x: c[0],
            y: c[1],
            r: r3(d / 2.0 + 0.7),
            color: ColorRole::PadGold,
        });
        holes.push(Shape::Circle {
            x: c[0],
            y: c[1],
            r: r3(d / 2.0),
            color: ColorRole::Hole,
        });
    }
    fill.extend(holes);

    // Silkscreen and labels from <plain> (layers 21 tPlace, 25 tNames).
    let mut silk = Vec::new();
    let mut labels = Vec::new();
    let silk_layer = |n: &Node| matches!(n.num("layer").map(|v| v as i32), Some(21) | Some(25));
    for n in plain.children.iter().filter(|n| silk_layer(n)) {
        match n.name.as_str() {
            "wire" => {
                let pts: Vec<[f64; 2]> = wire_points(n).iter().map(flip).collect();
                let width = r3(n.num("width").unwrap_or(0.15).max(0.15));
                for s in pts.windows(2) {
                    silk.push(Shape::Line {
                        x0: s[0][0],
                        y0: s[0][1],
                        x1: s[1][0],
                        y1: s[1][1],
                        width,
                        color: ColorRole::SilkWhite,
                    });
                }
            }
            "circle" => {
                let c = flip(&[n.num("x").unwrap_or(0.0), n.num("y").unwrap_or(0.0)]);
                silk.push(Shape::Arc {
                    x: c[0],
                    y: c[1],
                    r: r3(n.num("radius").unwrap_or(0.0)),
                    start_deg: 0.0,
                    sweep_deg: 360.0,
                    width: r3(n.num("width").unwrap_or(0.15).max(0.15)),
                    color: ColorRole::SilkWhite,
                });
            }
            "text" if !n.text.is_empty() && !n.text.starts_with('>') => {
                let Some(text) = brand_free(&n.text) else {
                    continue;
                };
                let c = flip(&[n.num("x").unwrap_or(0.0), n.num("y").unwrap_or(0.0)]);
                labels.push(ArtLabel {
                    text,
                    x_mm: c[0],
                    y_mm: c[1],
                    size_mm: r3(n.num("size").unwrap_or(1.27)),
                    rotation_deg: parse_rot(n.attr("rot")).1,
                    color_role: ColorRole::SilkWhite,
                });
            }
            _ => {}
        }
    }

    // Elements.
    let mut parts = Vec::new();
    let mut pads = Vec::new();
    let mut pad_holes = Vec::new();
    for el in board
        .child("elements")
        .into_iter()
        .flat_map(|e| e.kids("element"))
    {
        let (name, value, package, library) = (
            el.attr("name").unwrap_or(""),
            el.attr("value").unwrap_or(""),
            el.attr("package").unwrap_or(""),
            el.attr("library").unwrap_or(""),
        );
        let (mirrored, deg) = parse_rot(el.attr("rot"));
        let (x, y) = (el.num("x").unwrap_or(0.0), el.num("y").unwrap_or(0.0));
        if mirrored
            || skip_element(name, package)
            || x < -12.0
            || y < -12.0
            || x > w + 12.0
            || y > h + 12.0
        {
            continue;
        }
        let Some(pkg) = pkgs.get(&(library.to_string(), package.to_string())) else {
            continue;
        };
        let pkg = Pkg(pkg);
        let kind = classify(name, value, package, library);
        let xf = Xf::new(x, y, deg, h);
        for n in &pkg.0.children {
            let (lx, ly) = (n.num("x").unwrap_or(0.0), n.num("y").unwrap_or(0.0));
            match n.name.as_str() {
                "pad" => {
                    let c = xf.pt(lx, ly);
                    pads.push(Shape::Circle {
                        x: c[0],
                        y: c[1],
                        r: r3(pad_radius(n)),
                        color: ColorRole::PadGold,
                    });
                    pad_holes.push(Shape::Circle {
                        x: c[0],
                        y: c[1],
                        r: r3(n.num("drill").unwrap_or(0.8) / 2.0),
                        color: ColorRole::Hole,
                    });
                }
                "hole" => {
                    let c = xf.pt(lx, ly);
                    pad_holes.push(Shape::Circle {
                        x: c[0],
                        y: c[1],
                        r: r3(n.num("drill").unwrap_or(1.0) / 2.0),
                        color: ColorRole::Hole,
                    });
                }
                _ => {}
            }
        }
        let lb = match (pkg.body_bbox(), pkg.pad_bbox()) {
            (Some(b), Some(p)) if kind == PartKind::Header => [
                b[0].min(p[0]),
                b[1].min(p[1]),
                b[2].max(p[2]),
                b[3].max(p[3]),
            ],
            (Some(b), _) => b,
            (None, Some(p)) => p,
            (None, None) => continue,
        };
        let corners = [
            xf.pt(lb[0], lb[1]),
            xf.pt(lb[2], lb[1]),
            xf.pt(lb[2], lb[3]),
            xf.pt(lb[0], lb[3]),
        ];
        let Some(wb) = bbox_of(&corners) else {
            continue;
        };
        let axis_aligned = (deg / 90.0 - (deg / 90.0).round()).abs() < 1e-6;
        let shapes = if axis_aligned {
            part_shapes(kind, value, package, wb)
        } else {
            vec![Shape::Polygon {
                points: corners.to_vec(),
                color: ColorRole::ChipBlack,
            }]
        };
        parts.push(ArtPart {
            name: name.to_string(),
            kind,
            bbox: wb,
            shapes,
        });
        // Smashed element name printed on the silkscreen.
        for a in el.kids("attribute") {
            let layer = a.num("layer").map(|v| v as i32);
            let printed = matches!(name, "RESET" | "ICSP" | "ICSP1" | "L" | "TX" | "RX" | "ON");
            if printed && a.attr("name") == Some("NAME") && matches!(layer, Some(21) | Some(25)) {
                let c = flip(&[a.num("x").unwrap_or(0.0), a.num("y").unwrap_or(0.0)]);
                labels.push(ArtLabel {
                    text: name.to_string(),
                    x_mm: c[0],
                    y_mm: c[1],
                    size_mm: r3(a.num("size").unwrap_or(1.0)),
                    rotation_deg: parse_rot(a.attr("rot")).1,
                    color_role: ColorRole::SilkWhite,
                });
            }
        }
    }
    pads.extend(pad_holes);

    // Text anchored off the board (credits, "MADE IN ITALY") is not printed on the board itself.
    labels.retain(|l| (0.0..=w).contains(&l.x_mm) && (0.0..=h).contains(&l.y_mm));

    Ok(BoardArt {
        name: title.to_string(),
        source: format!("Arduino {file}, {LICENSE}, see NOTICE-art.md"),
        width_mm: r3(w),
        height_mm: r3(h),
        layers: vec![
            ArtLayer {
                kind: LayerKind::BoardFill,
                shapes: fill,
            },
            ArtLayer {
                kind: LayerKind::Silkscreen,
                shapes: silk,
            },
            ArtLayer {
                kind: LayerKind::Copper,
                shapes: pads,
            },
        ],
        labels,
        components: parts,
    })
}

fn hex(c: ColorRole) -> &'static str {
    match c {
        ColorRole::PcbTeal => "#00878f",
        ColorRole::Copper => "#b87333",
        ColorRole::SilkWhite => "#f2f2f2",
        ColorRole::PadGold => "#d4af37",
        ColorRole::ChipBlack => "#1c1c1c",
        ColorRole::Metal => "#b9bcc0",
        ColorRole::ConnectorBlack => "#2b2b2b",
        ColorRole::LedRed => "#e03030",
        ColorRole::LedYellow => "#e8c020",
        ColorRole::LedGreen => "#30c050",
        ColorRole::CapacitorTan => "#b89868",
        ColorRole::ResistorBody => "#6a5a48",
        ColorRole::Hole => "#202428",
    }
}

fn svg_shape(s: &Shape, out: &mut String) {
    use std::fmt::Write;
    let _ = match s {
        Shape::Rect { x0, y0, x1, y1, color } => writeln!(
            out,
            "<rect x=\"{x0}\" y=\"{y0}\" width=\"{}\" height=\"{}\" fill=\"{}\"/>",
            x1 - x0,
            y1 - y0,
            hex(*color)
        ),
        Shape::RoundedRect { x0, y0, x1, y1, radius, color } => writeln!(
            out,
            "<rect x=\"{x0}\" y=\"{y0}\" width=\"{}\" height=\"{}\" rx=\"{radius}\" fill=\"{}\"/>",
            x1 - x0,
            y1 - y0,
            hex(*color)
        ),
        Shape::Circle { x, y, r, color } => writeln!(
            out,
            "<circle cx=\"{x}\" cy=\"{y}\" r=\"{r}\" fill=\"{}\"/>",
            hex(*color)
        ),
        Shape::Line { x0, y0, x1, y1, width, color } => writeln!(
            out,
            "<line x1=\"{x0}\" y1=\"{y0}\" x2=\"{x1}\" y2=\"{y1}\" stroke=\"{}\" stroke-width=\"{width}\"/>",
            hex(*color)
        ),
        Shape::Polygon { points, color } => {
            let p: Vec<String> = points.iter().map(|p| format!("{},{}", p[0], p[1])).collect();
            writeln!(out, "<polygon points=\"{}\" fill=\"{}\"/>", p.join(" "), hex(*color))
        }
        Shape::Arc { x, y, r, start_deg, sweep_deg, width, color } => {
            let p: Vec<String> = arc_points(*x, *y, *r, *start_deg, *sweep_deg)
                .iter()
                .map(|p| format!("{},{}", p[0], p[1]))
                .collect();
            writeln!(
                out,
                "<polyline points=\"{}\" fill=\"none\" stroke=\"{}\" stroke-width=\"{width}\"/>",
                p.join(" "),
                hex(*color)
            )
        }
    };
}

/// Standalone SVG preview (open in a browser). Same draw order as the renderer.
pub fn to_svg(art: &BoardArt) -> String {
    use std::fmt::Write;
    let m = 8.0;
    let mut s = String::new();
    let _ = writeln!(
        s,
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"{} {} {} {}\" width=\"{}\">",
        -m,
        -m,
        art.width_mm + 2.0 * m,
        art.height_mm + 2.0 * m,
        (art.width_mm + 2.0 * m) * 10.0
    );
    let _ = writeln!(
        s,
        "<rect x=\"{}\" y=\"{}\" width=\"100%\" height=\"100%\" fill=\"{}\"/>",
        -m,
        -m,
        hex(ColorRole::Hole)
    );
    let (copper, other): (Vec<&ArtLayer>, Vec<&ArtLayer>) =
        art.layers.iter().partition(|l| l.kind == LayerKind::Copper);
    for l in other {
        l.shapes.iter().for_each(|sh| svg_shape(sh, &mut s));
    }
    for c in &art.components {
        c.shapes.iter().for_each(|sh| svg_shape(sh, &mut s));
    }
    for l in copper {
        l.shapes.iter().for_each(|sh| svg_shape(sh, &mut s));
    }
    for l in &art.labels {
        let text = l.text.replace('&', "&amp;").replace('<', "&lt;");
        let _ = writeln!(
            s,
            "<text x=\"{}\" y=\"{}\" font-size=\"{}\" font-family=\"sans-serif\" fill=\"{}\" transform=\"rotate({} {} {})\">{}</text>",
            l.x_mm,
            l.y_mm,
            l.size_mm * 1.2,
            hex(l.color_role),
            -l.rotation_deg,
            l.x_mm,
            l.y_mm,
            text
        );
    }
    s.push_str("</svg>\n");
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arc_helper_matches_eagle_corner() {
        // Uno corner: (66.04,1) -> (65.04,0), curve -90, centre (65.04,1).
        let w = xml::parse("<wire x1=\"66.04\" y1=\"1\" x2=\"65.04\" y2=\"0\" curve=\"-90\"/>")
            .unwrap();
        let pts = wire_points(&w);
        assert!(pts.len() > 3);
        for p in &pts {
            assert!(
                ((p[0] - 65.04).hypot(p[1] - 1.0) - 1.0).abs() < 1e-6,
                "{p:?}"
            );
        }
        let mid = pts[pts.len() / 2];
        assert!(mid[0] > 65.5 && mid[1] < 0.5, "arc bulges outward: {mid:?}");
    }

    #[test]
    fn rotation_matches_documented_r270() {
        // docs/board-format.md: R270 maps local (x, y) to (y, -x).
        let xf = Xf::new(0.0, 0.0, 270.0, 0.0);
        let p = xf.pt(1.0, 2.0);
        assert_eq!(p, [2.0, 1.0]); // wy = -1, flipped with h = 0 gives +1
    }

    #[test]
    fn brand_free_drops_brand_and_keeps_model_labels() {
        for s in [
            "Arduino",
            "ARDUINO",
            "Arduino.org",
            "www.arduino.cc",
            "TM",
            "tm",
            "MADE IN",
            "ITALY",
        ] {
            assert_eq!(brand_free(s), None, "{s:?} must be dropped");
        }
        for s in [
            "UNO R3",
            "MEGA 2560",
            "ICSP",
            "ON",
            "RESET",
            "DIGITAL",
            "ANALOG IN",
            "TX",
            "RX",
        ] {
            assert_eq!(brand_free(s).as_deref(), Some(s), "{s:?} must be kept");
        }
        // The bare model word becomes the neutral designation.
        assert_eq!(brand_free("UNO").as_deref(), Some("UNO R3"));
    }

    #[test]
    fn classify_known_parts() {
        assert_eq!(
            classify("ZU4", "ATMEGA328P-PU", "DIL28-3", "SmartPrj"),
            PartKind::Mcu
        );
        assert_eq!(
            classify("X2", "USB-B_TH", "PN61729", "SmartPrj"),
            PartKind::UsbConnector
        );
        assert_eq!(
            classify("RESET", "TS42", "TS42", "x"),
            PartKind::ResetButton
        );
        assert_eq!(classify("IOL", "8x1F", "1X08", "x"), PartKind::Header);
        assert_eq!(
            classify("L", "YELLOW", "CHIP-LED0805", "led"),
            PartKind::Led
        );
    }
}
