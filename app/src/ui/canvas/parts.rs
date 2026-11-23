//! Parts on breadboards: drawing, hit-testing, placement ghost, move and rotate. A part sits on
//! one breadboard (its legs share it); it is drawn turned with that breadboard.
use super::breadboards::compose;
use super::Frame;
use crate::emulator::Snapshot;
use crate::placement::{self, Check, Geom, PlaceError};
use crate::project::{PlacedPart, Project, Rotation};
use crate::ui::palette::{fmt_ohm, led_rgb, paint_part, Editor, Moving, Selection};
use crate::view::Mm;
use egui::{Color32, Rect, Stroke};
use pinboard_core::circuit::breadboard::Hole;
use pinboard_core::circuit::component::{Behavior, Component};
use pinboard_core::circuit::component_loader::ComponentLibrary;
use pinboard_core::circuit::grid::PITCH_MM;

/// Pin 0 position in mm and the rotation a part is drawn with (its own plus its breadboard's).
fn pose(project: &Project, p: &PlacedPart) -> Option<(Mm, Rotation)> {
    let bb = project.breadboard(p.origin.0)?;
    let p0 = bb.hole_mm(p.origin.1)?;
    Some((p0, compose(p.rotation, bb.rotation)))
}

/// Topmost part whose body contains `mm`.
pub(super) fn part_at(project: &Project, lib: &ComponentLibrary, mm: Mm) -> Option<String> {
    project
        .components
        .iter()
        .rev()
        .find(|p| {
            let (Some(def), Some((p0, rot))) = (lib.get(&p.component), pose(project, p)) else {
                return false;
            };
            Geom::of(def, rot).contains((mm.0 - p0.0, mm.1 - p0.1))
        })
        .map(|p| p.id.clone())
}

/// Pin 0 of part `id` in mm (for the grab offset of a move).
pub(super) fn part_origin_mm(project: &Project, id: &str) -> Option<Mm> {
    pose(project, project.part(id)?).map(|(p0, _)| p0)
}

pub(super) fn draw(
    fr: &Frame,
    project: &Project,
    lib: &ComponentLibrary,
    ed: &Editor,
    snap: &Snapshot,
) {
    let (painter, v) = (fr.p, &fr.v);
    for p in &project.components {
        let (Some(def), Some((p0, rot))) = (lib.get(&p.component), pose(project, p)) else {
            continue;
        };
        let g = Geom::of(def, rot);
        let map = |q: (f64, f64)| fr.pos((p0.0 + q.0, p0.1 + q.1));
        let label = p.resistance_ohm.or(match def.behavior {
            Behavior::Resistor { resistance_ohm } => Some(resistance_ohm),
            _ => None,
        });
        let label = label.map(fmt_ohm);
        let pressed = ed.pressed.as_deref() == Some(p.id.as_str());
        paint_part(
            painter,
            def,
            &g,
            &map,
            v.scale,
            None,
            p.color,
            label.as_deref(),
            pressed,
        );
        if let Behavior::Led { color, .. } = &def.behavior {
            let b = snap
                .leds
                .iter()
                .find(|l| l.id == p.id)
                .map_or(0.0, |l| l.brightness);
            if b > 0.02 {
                let col = led_rgb(p.color.unwrap_or(*color));
                let r = Rect::from_two_pos(
                    map((g.center.0 - g.half.0, g.center.1 - g.half.1)),
                    map((g.center.0 + g.half.0, g.center.1 + g.half.1)),
                );
                let (c, rad) = (map(g.center), r.width().min(r.height()) / 2.0);
                let b = b.min(1.0);
                painter.circle_filled(c, rad * (1.0 + 1.6 * b), col.gamma_multiply(0.35 * b));
                painter.circle_filled(c, rad, col.gamma_multiply(b.max(0.3)));
                painter.circle_filled(c, rad * 0.4, Color32::WHITE.gamma_multiply(0.6 * b));
                painter.circle_stroke(c, rad, Stroke::new(1.0, Color32::from_gray(40)));
            }
        }
        if ed.selection == Selection::Part(p.id.clone()) {
            let r = Rect::from_two_pos(
                map((g.center.0 - g.half.0, g.center.1 - g.half.1)),
                map((g.center.0 + g.half.0, g.center.1 + g.half.1)),
            )
            .expand(3.0);
            painter.rect_stroke(r, 3.0, Stroke::new(2.0, fr.pal.hover));
        }
    }
}

/// A part about to be placed, with the verdict.
pub(super) struct Ghost {
    pub bb: usize,
    pub hole: Hole,
    pub check: Check,
    /// Pin 0 in mm and drawing rotation.
    pub p0: Mm,
    pub rot: Rotation,
}

/// Nearest hole of any breadboard to `anchor_mm` (within 1.6 pitches), checked for `def` turned
/// by `rot` (relative to that breadboard). `ignore`: a part being moved.
pub(super) fn ghost(
    project: &Project,
    lib: &ComponentLibrary,
    def: &Component,
    rot: Rotation,
    anchor_mm: Mm,
    reach: f64,
    ignore: Option<&str>,
) -> Option<Ghost> {
    let (bb_id, hole) = project.nearest_hole_mm(anchor_mm, reach)?;
    let spec = project.breadboard(bb_id)?;
    let occ = placement::occupancy(&project.breadboards, &project.components, lib);
    let check = placement::check(bb_id, &spec.build(), def, hole, rot, &occ, ignore);
    Some(Ghost {
        bb: bb_id,
        hole,
        check,
        p0: spec.hole_mm(hole)?,
        rot: compose(rot, spec.rotation),
    })
}

/// Default search radius for a drop: 1.6 pitches.
pub(super) const DROP_REACH_MM: f64 = 1.6 * PITCH_MM;

/// Draw the ghost (green when valid, red otherwise); returns the reason when invalid.
pub(super) fn paint_ghost(fr: &Frame, def: &Component, g: &Ghost) -> Option<String> {
    let geom = Geom::of(def, g.rot);
    let map = |q: (f64, f64)| fr.pos((g.p0.0 + q.0, g.p0.1 + q.1));
    let tint = if g.check.ok() {
        Color32::from_rgb(80, 200, 100)
    } else {
        Color32::from_rgb(230, 70, 70)
    };
    paint_part(
        fr.p,
        def,
        &geom,
        &map,
        fr.v.scale,
        Some(tint),
        None,
        None,
        false,
    );
    g.check.error.as_ref().map(reason)
}

/// Human wording of a placement error.
pub(super) fn reason(e: &PlaceError) -> String {
    match e {
        PlaceError::NoAnchor => "drop on a breadboard hole".into(),
        PlaceError::OutOfBounds { pin } => {
            format!("leg {} would be off the breadboard", pin + 1)
        }
        PlaceError::Occupied { pin, by } => format!("leg {} hits a hole used by {by}", pin + 1),
    }
}

/// Add the part for a valid ghost (one undo step) and select it.
pub(super) fn commit(project: &mut Project, ed: &mut Editor, name: &str, rot: Rotation, g: &Ghost) {
    ed.history.record(project);
    let id = project.unique_id(name);
    let mut part = PlacedPart::new(&id, name, g.hole, rot);
    part.origin.0 = g.bb;
    project.add_part(part);
    ed.selection = Selection::Part(id);
    ed.message = g.check.warnings.first().cloned();
}

/// Follow the pointer with a dragged part; moves between breadboards too.
pub(super) fn drag_move(
    project: &mut Project,
    lib: &ComponentLibrary,
    ed: &mut Editor,
    m: &Moving,
    pointer_mm: Mm,
) {
    let Some(cur) = project.part(&m.id).cloned() else {
        return;
    };
    let Some(def) = lib.get(&cur.component) else {
        return;
    };
    let target = (pointer_mm.0 - m.grab_mm.0, pointer_mm.1 - m.grab_mm.1);
    let Some(g) = ghost(
        project,
        lib,
        def,
        cur.rotation,
        target,
        1.2 * PITCH_MM,
        Some(&m.id),
    ) else {
        return;
    };
    if (g.bb, g.hole) == cur.origin {
        return;
    }
    if g.check.ok() {
        if !m.recorded {
            ed.history.record(project);
            if let Some(mm2) = ed.moving.as_mut() {
                mm2.recorded = true;
            }
        }
        if let Some(p) = project.part_mut(&m.id) {
            p.origin = (g.bb, g.hole);
        }
        ed.message = g.check.warnings.first().cloned();
    } else {
        ed.message = g.check.error.as_ref().map(reason);
    }
}

/// Rotate the selected part a quarter turn (R), refused when it does not fit.
pub(super) fn rotate(project: &mut Project, lib: &ComponentLibrary, ed: &mut Editor, id: &str) {
    let Some(cur) = project.part(id).cloned() else {
        return;
    };
    let (Some(def), Some(spec)) = (lib.get(&cur.component), project.breadboard(cur.origin.0))
    else {
        return;
    };
    let next = cur.rotation.cw();
    let occ = placement::occupancy(&project.breadboards, &project.components, lib);
    let c = placement::check(
        cur.origin.0,
        &spec.build(),
        def,
        cur.origin.1,
        next,
        &occ,
        Some(id),
    );
    if c.ok() {
        ed.history.record(project);
        if let Some(p) = project.part_mut(id) {
            p.rotation = next;
        }
    } else {
        ed.message = c.error.as_ref().map(reason);
    }
}
