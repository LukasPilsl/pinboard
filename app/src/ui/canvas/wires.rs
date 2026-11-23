//! Jumper wires: the wire tool (start and end on any breadboard hole or header pin), drawing,
//! hit-testing and the hover ring with its tooltip.
use super::Frame;
use crate::placement;
use crate::project::{Project, WIRE_COLORS};
use crate::ui::palette::Editor;
use crate::view::{self, Endpoint, Mm};
use egui::{Color32, Stroke};
use pinboard_core::board::Board;
use pinboard_core::circuit::circuit::Circuit;
use pinboard_core::circuit::component_loader::ComponentLibrary;
use pinboard_core::circuit::grid::PITCH_MM;
use pinboard_core::circuit::netlist::Node;

/// A click with the wire tool: the first one starts a wire at `hover`, the second ends it.
pub(super) fn click(project: &mut Project, ed: &mut Editor, hover: Option<&Endpoint>) {
    let Some(end) = hover else {
        return;
    };
    let Some(a) = ed.wire_start.clone() else {
        ed.wire_start = Some(end.node.clone());
        ed.message = None;
        return;
    };
    match project.check_wire(&a, &end.node) {
        Ok(()) => {
            ed.history.record(project);
            let _ = project.add_wire(a, end.node.clone());
            ed.wire_start = None;
            ed.message = None;
        }
        Err(e) => ed.message = Some(e.to_string()),
    }
}

/// Rubber band from the wire start to the hovered endpoint or the pointer.
pub(super) fn preview(
    fr: &Frame,
    project: &Project,
    board: &Board,
    start: &Node,
    hover: Option<&Endpoint>,
    pointer: egui::Pos2,
) {
    let bo = project.board_origin_mm();
    let end_mm = hover.map(|h| h.mm);
    let Some(am) = view::node_mm(start, board, bo, project, end_mm) else {
        return;
    };
    let end = end_mm.map_or(pointer, |m| fr.pos(m));
    fr.p.line_segment([fr.pos(am), end], Stroke::new(2.0, fr.pal.hover));
    fr.p.circle_filled(fr.pos(am), 4.0, fr.pal.hover);
}

pub(super) fn draw(fr: &Frame, project: &Project, board: &Board, selected: Option<usize>) {
    let bo = project.board_origin_mm();
    let w = (0.5 * fr.v.scale).clamp(2.0, 6.0);
    for (i, wire) in project.wires.iter().enumerate() {
        let Some((a, b)) = view::wire_ends_mm(&wire.a, &wire.b, board, bo, project) else {
            continue;
        };
        let (r, g, bl) = WIRE_COLORS[project.wire_color(i)].1;
        let (pa, pb) = (fr.pos(a), fr.pos(b));
        let sel = selected == Some(i);
        if sel {
            fr.p.line_segment([pa, pb], Stroke::new(w + 4.0, fr.pal.hover));
        }
        fr.p.line_segment(
            [pa, pb],
            Stroke::new(w + 1.0, Color32::from_black_alpha(120)),
        );
        fr.p.line_segment([pa, pb], Stroke::new(w, Color32::from_rgb(r, g, bl)));
        for c in [pa, pb] {
            fr.p.circle_filled(c, w * 0.9 + 1.0, fr.pal.text);
            fr.p.circle_filled(c, w * 0.45, Color32::from_rgb(r, g, bl));
        }
    }
}

/// Index of the wire within a click tolerance of `mm`, nearest first.
pub(super) fn wire_at(project: &Project, board: &Board, mm: Mm, tol_mm: f64) -> Option<usize> {
    let bo = project.board_origin_mm();
    project
        .wires
        .iter()
        .enumerate()
        .filter_map(|(i, w)| {
            let (a, b) = view::wire_ends_mm(&w.a, &w.b, board, bo, project)?;
            let d = placement::dist_to_segment(mm, a, b);
            (d < tol_mm.max(PITCH_MM * 0.4)).then_some((d, i))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, i)| i)
}

/// "net: GND" / "net: D13 + 2 more" for the net of `node` once it has something connected.
pub(super) fn net_label(
    project: &Project,
    lib: &ComponentLibrary,
    board: &Board,
    node: &Node,
) -> Option<String> {
    let spec = project.to_circuit_spec(lib).ok()?;
    let circuit = Circuit::build(board, &project.instance_library(lib), &spec).ok()?;
    let nl = circuit.netlist();
    let id = nl.net_of(node)?;
    let nets = nl.nets();
    let net = nets.get(id)?;
    if net.members.len() < 2 {
        return None;
    }
    let mut names: Vec<String> = net
        .members
        .iter()
        .filter_map(|m| match m {
            Node::BoardPin(n) => Some(n.clone()),
            _ => None,
        })
        .collect();
    names.dedup();
    Some(match names.len() {
        0 => format!("net of {} points", net.members.len()),
        1 => format!("net: {}", names[0]),
        n => format!("net: {} + {} more", names[0], n - 1),
    })
}

/// Text of the tooltip for a hovered endpoint.
pub(super) fn tip_text(
    project: &Project,
    board: &Board,
    e: &Endpoint,
    net: Option<&str>,
) -> String {
    let mut t = match (&e.pin, &e.node) {
        (Some(p), _) => format!(
            "{}  ({})",
            view::pin_description(board, &p.name),
            super::board::header_name(board, p.header)
        ),
        (None, Node::Hole { breadboard, hole }) => {
            let n = if project.breadboards.len() > 1 {
                format!(" (breadboard {})", breadboard + 1)
            } else {
                String::new()
            };
            format!("{}{n}", view::hole_label(*hole))
        }
        _ => String::new(),
    };
    if let Some(n) = net {
        t.push_str("  |  ");
        t.push_str(n);
    }
    t
}
