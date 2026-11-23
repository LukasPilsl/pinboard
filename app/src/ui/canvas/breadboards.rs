//! Breadboards as placeable components: drawing at any origin and rotation, the placement
//! ghost, move, rotate and delete. All edits go through `Project` and the undo history.
use super::Frame;
use crate::project::{Project, Rotation};
use crate::ui::palette::{Editor, MovingBb, Selection};
use crate::view::{self, Mm};
use egui::{Align2, Color32, FontId, Mesh, Rect, Stroke, Vec2};
use pinboard_core::board::Board;
use pinboard_core::circuit::breadboard::{
    BreadboardId, BreadboardPreset, BreadboardSpec, Hole, Polarity, RailSide,
};
use pinboard_core::circuit::grid::{self, GridPos, PITCH_MM};

/// `r` turned further by the breadboard's own rotation (a part is drawn rotated with its board).
pub(super) fn compose(r: Rotation, bb_turns: u8) -> Rotation {
    (0..bb_turns % 4).fold(r, |acc, _| acc.cw())
}

fn rails() -> [(RailSide, Polarity); 4] {
    [
        (RailSide::Top, Polarity::Plus),
        (RailSide::Top, Polarity::Minus),
        (RailSide::Bottom, Polarity::Minus),
        (RailSide::Bottom, Polarity::Plus),
    ]
}

/// Draw one breadboard. `tint`: ghost overlay colour; `selected`: outline.
pub(super) fn draw(fr: &Frame, spec: &BreadboardSpec, selected: bool, tint: Option<Color32>) {
    let (p, pal, v, clip) = (fr.p, fr.pal, &fr.v, fr.rect);
    let bb = spec.build();
    let pm = PITCH_MM;
    let m = |c: Mm| fr.pos(view::bb_to_mm(spec, c));
    let r = |a: Mm, b: Mm| Rect::from_two_pos(m(a), m(b));
    let (bx0, by0, bx1, by1) = view::bb_body_cells(spec);
    let body = r((bx0, by0), (bx1, by1));
    if !body.intersects(clip) {
        return;
    }
    let round = 0.4 * pm as f32 * v.scale;
    p.rect_filled(body, round, pal.bb_body);
    p.rect_stroke(body, round, Stroke::new(1.0, pal.bb_edge));
    let w = bx1;
    let (x0, x1) = (0.3, w - 0.3);
    p.rect_filled(r((x0, 7.6), (x1, 9.4)), 0.0, pal.gap);
    if bb.rail_len > 0 {
        let sw = (0.25 * pm as f32 * v.scale).clamp(1.0, 4.0);
        for (y, c) in [
            (-0.3, pal.plus),
            (1.4, pal.minus),
            (15.6, pal.minus),
            (17.3, pal.plus),
        ] {
            p.line_segment([m((x0, y)), m((x1, y))], Stroke::new(sw, c));
        }
    }
    let pitch = v.pitch_px();
    if pitch < 4.0 {
        // Far zoom: strips as bars instead of holes.
        for row in 1..=bb.rows {
            for (a, b) in [(3.0, 7.0), (10.0, 14.0)] {
                let q = r((row as f64 - 0.35, a - 0.4), (row as f64 + 0.35, b + 0.4));
                if q.intersects(clip) {
                    p.rect_filled(q, 0.0, pal.hole);
                }
            }
        }
        for (side, pol) in rails() {
            let a = bb.hole_cell(Hole::rail(side, pol, 0));
            let b = bb.hole_cell(Hole::rail(side, pol, bb.rail_len.saturating_sub(1)));
            let (Some(a), Some(b)) = (a, b) else {
                continue;
            };
            let q = r(
                (a.0 as f64 - 0.4, a.1 as f64 - 0.35),
                (b.0 as f64 + 0.4, b.1 as f64 + 0.35),
            );
            if q.intersects(clip) {
                p.rect_filled(q, 0.0, pal.hole);
            }
        }
    } else {
        let mut mesh = Mesh::default();
        let hs = (pitch * 0.34).max(1.5);
        let cull = clip.expand(hs);
        for h in bb.holes() {
            if let Some(mm) = bb.hole_mm_at(spec.origin_cell, spec.rotation, h) {
                let c = fr.pos(mm);
                if cull.contains(c) {
                    mesh.add_colored_rect(Rect::from_center_size(c, Vec2::splat(hs)), pal.hole);
                }
            }
        }
        p.add(mesh);
        if pitch >= 14.0 {
            let f = FontId::proportional((pitch * 0.38).clamp(8.0, 13.0));
            for row in 1..=bb.rows {
                if row == 1 || row % 5 == 0 {
                    let c = m((row as f64, 2.2));
                    if cull.contains(c) {
                        p.text(
                            c,
                            Align2::CENTER_CENTER,
                            row.to_string(),
                            f.clone(),
                            pal.hole,
                        );
                    }
                }
            }
            for (i, ch) in ('a'..='j').enumerate() {
                let y = 3 + i as u32 + 2 * u32::from(i >= 5);
                let c = m((0.45, y as f64));
                if cull.contains(c) {
                    p.text(
                        c,
                        Align2::CENTER_CENTER,
                        ch.to_string(),
                        f.clone(),
                        pal.hole,
                    );
                }
            }
        }
    }
    if let Some(t) = tint {
        p.rect_filled(body, round, t.gamma_multiply(0.45));
    }
    if selected {
        p.rect_stroke(body.expand(2.0), round, Stroke::new(2.0, pal.hover));
    }
}

/// A breadboard about to be placed.
pub(super) struct Ghost {
    pub spec: BreadboardSpec,
    /// Why it cannot be placed here.
    pub err: Option<String>,
}

/// The preset centred on `pointer_mm`, snapped to the grid, with the overlap check.
pub(super) fn ghost(
    project: &Project,
    board: &Board,
    preset: &BreadboardPreset,
    turns: u8,
    pointer_mm: Mm,
) -> Option<Ghost> {
    let base = BreadboardSpec::new(project.next_breadboard_id().0, preset.clone());
    let (w, h) = base.clone().at(GridPos::default(), turns).size_cells();
    let origin = grid::snap(
        pointer_mm.0 - w as f64 * PITCH_MM / 2.0,
        pointer_mm.1 - h as f64 * PITCH_MM / 2.0,
    )
    .ok()?;
    let spec = base.at(origin, turns);
    let err = project
        .check_breadboard(board, &spec, None)
        .err()
        .map(|e| e.to_string());
    Some(Ghost { spec, err })
}

/// Place the ghost for real (one undo step) and select it.
pub(super) fn commit(project: &mut Project, ed: &mut Editor, board: &Board, g: &Ghost) {
    if let Some(e) = &g.err {
        ed.message = Some(e.clone());
        return;
    }
    ed.history.record(project);
    let (preset, origin, turns) = (g.spec.preset.clone(), g.spec.origin_cell, g.spec.rotation);
    match project.add_breadboard(board, preset, origin, turns) {
        Ok(id) => {
            ed.selection = Selection::Breadboard(id.index());
            ed.message = None;
        }
        Err(e) => {
            ed.history.undo(project);
            ed.message = Some(e.to_string());
        }
    }
}

/// Begin dragging breadboard `id` grabbed at `press_mm`.
pub(super) fn start_move(ed: &mut Editor, project: &Project, id: usize, press_mm: Mm) {
    if let Some(b) = project.breadboard(id) {
        let o = b.origin_cell.to_mm();
        ed.moving_bb = Some(MovingBb {
            id,
            grab_mm: (press_mm.0 - o.0, press_mm.1 - o.1),
            recorded: false,
        });
    }
}

/// Follow the pointer; each new grid cell is re-validated, an invalid one keeps the last good.
pub(super) fn drag_move(project: &mut Project, ed: &mut Editor, board: &Board, pointer_mm: Mm) {
    let Some(m) = ed.moving_bb.clone() else {
        return;
    };
    let Some(cur) = project.breadboard(m.id).cloned() else {
        return;
    };
    let Ok(origin) = grid::snap(pointer_mm.0 - m.grab_mm.0, pointer_mm.1 - m.grab_mm.1) else {
        return;
    };
    if origin == cur.origin_cell {
        return;
    }
    let next = cur.clone().at(origin, cur.rotation);
    match project.check_breadboard(board, &next, Some(cur.id)) {
        Ok(()) => {
            if !m.recorded {
                ed.history.record(project);
                if let Some(mb) = ed.moving_bb.as_mut() {
                    mb.recorded = true;
                }
            }
            let _ = project.set_breadboard_pose(board, cur.id, origin, cur.rotation);
            ed.message = None;
        }
        Err(e) => ed.message = Some(e.to_string()),
    }
}

/// Quarter turn clockwise (R), refused on overlap.
pub(super) fn rotate(project: &mut Project, ed: &mut Editor, board: &Board, id: usize) {
    let Some(cur) = project.breadboard(id).cloned() else {
        return;
    };
    let turns = (cur.rotation + 1) % 4;
    let next = cur.clone().at(cur.origin_cell, turns);
    match project.check_breadboard(board, &next, Some(cur.id)) {
        Ok(()) => {
            ed.history.record(project);
            let _ = project.set_breadboard_pose(board, cur.id, cur.origin_cell, turns);
            ed.message = None;
        }
        Err(e) => ed.message = Some(format!("cannot rotate: {e}")),
    }
}

/// Delete with its parts and wires (one undo step brings everything back).
pub(super) fn delete(project: &mut Project, ed: &mut Editor, id: usize) {
    let (parts, wires) = (project.components.len(), project.wires.len());
    ed.history.record(project);
    if project.remove_breadboard(BreadboardId(id as u32)) {
        ed.message = Some(format!(
            "Breadboard removed with {} part(s) and {} wire(s); Ctrl+Z undoes",
            parts - project.components.len(),
            wires - project.wires.len()
        ));
    } else {
        ed.history.undo(project);
    }
    ed.selection = Selection::None;
}
