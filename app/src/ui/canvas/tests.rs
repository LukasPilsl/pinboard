//! Headless tests of the canvas editing logic (no egui context).
use super::{after_history_step, breadboards, parts, pick, wires, Pick};
use crate::project::{PlacedPart, Project, Rotation, WIRE_COLORS};
use crate::ui::palette::{Editor, Moving, Selection};
use crate::view::{self, View};
use pinboard_core::board::Board;
use pinboard_core::circuit::breadboard::{
    BreadboardId, BreadboardPreset, Hole, Polarity, RailSide,
};
use pinboard_core::circuit::circuit::Circuit;
use pinboard_core::circuit::component_loader::ComponentLibrary;
use pinboard_core::circuit::grid::{GridPos, PITCH_MM};
use pinboard_core::circuit::netlist::Node;
use pinboard_core::mcu::PinBus;

fn root() -> String {
    format!("{}/..", env!("CARGO_MANIFEST_DIR"))
}
fn uno() -> Board {
    Board::load(format!("{}/boards/uno/board.toml", root())).unwrap()
}
fn lib() -> ComponentLibrary {
    ComponentLibrary::scan(format!("{}/components", root())).unwrap()
}
fn hole(bb: usize, c: char, r: u32) -> Node {
    Node::Hole {
        breadboard: bb,
        hole: Hole::strip(c, r),
    }
}

/// Place a preset through the same ghost/commit path the canvas uses.
fn place(
    p: &mut Project,
    ed: &mut Editor,
    b: &Board,
    preset: BreadboardPreset,
    at: GridPos,
) -> Option<usize> {
    let mm = (
        at.x as f64 * PITCH_MM + 10.0 * PITCH_MM,
        at.y as f64 * PITCH_MM + 9.0 * PITCH_MM,
    );
    let g = breadboards::ghost(p, b, &preset, 0, mm)?;
    let before = p.breadboards.len();
    breadboards::commit(p, ed, b, &g);
    (p.breadboards.len() > before).then(|| p.breadboards.last().unwrap().id.index())
}

#[test]
fn add_move_rotate_delete_breadboard_with_undo_redo() {
    let b = uno();
    let mut p = Project::default_for("uno", &b);
    let mut ed = Editor::default();
    let rev0 = p.revision();
    // Add: a half breadboard below the first one.
    let id = place(
        &mut p,
        &mut ed,
        &b,
        BreadboardPreset::Half,
        GridPos::new(30, 30),
    )
    .unwrap();
    assert_eq!(id, 1);
    assert_eq!(p.breadboards.len(), 2);
    assert_ne!(p.revision(), rev0);
    assert_eq!(ed.selection, Selection::Breadboard(1));
    // Move by dragging: grab at the origin, pointer 3 cells right.
    let o = p.breadboard(1).unwrap().origin_cell;
    let start = o.to_mm();
    breadboards::start_move(&mut ed, &p, 1, start);
    let rev = p.revision();
    breadboards::drag_move(&mut p, &mut ed, &b, (start.0 + 3.0 * PITCH_MM, start.1));
    assert_eq!(
        p.breadboard(1).unwrap().origin_cell,
        GridPos::new(o.x + 3, o.y)
    );
    assert_ne!(p.revision(), rev);
    ed.moving_bb = None;
    // Rotate a quarter turn.
    breadboards::rotate(&mut p, &mut ed, &b, 1);
    assert_eq!(p.breadboard(1).unwrap().rotation, 1);
    // Undo walks back: rotate, move, add.
    assert!(ed.history.undo(&mut p));
    assert_eq!(p.breadboard(1).unwrap().rotation, 0);
    assert!(ed.history.undo(&mut p));
    assert_eq!(p.breadboard(1).unwrap().origin_cell, o);
    assert!(ed.history.undo(&mut p));
    assert_eq!(p.breadboards.len(), 1);
    // Redo the add and delete it again; undo restores it.
    assert!(ed.history.redo(&mut p));
    assert_eq!(p.breadboards.len(), 2);
    breadboards::delete(&mut p, &mut ed, 1);
    assert_eq!(p.breadboards.len(), 1);
    assert_eq!(ed.selection, Selection::None);
    assert!(ed.history.undo(&mut p));
    assert_eq!(p.breadboards.len(), 2);
}

#[test]
fn overlap_with_board_and_breadboards_is_rejected_touching_is_fine() {
    let b = uno();
    let mut p = Project::default_for("uno", &b);
    let mut ed = Editor::default();
    // Centred on the Arduino board: overlaps it.
    let g = breadboards::ghost(&p, &b, &BreadboardPreset::Mini, 0, (30.0, 25.0)).unwrap();
    assert!(
        g.err.as_deref().is_some_and(|e| e.contains("overlap")),
        "{:?}",
        g.err
    );
    breadboards::commit(&mut p, &mut ed, &b, &g);
    assert_eq!(p.breadboards.len(), 1);
    assert!(ed.message.is_some());
    // Over the first breadboard.
    let first = p.breadboard(0).unwrap().origin_cell.to_mm();
    let g = breadboards::ghost(
        &p,
        &b,
        &BreadboardPreset::Mini,
        0,
        (first.0 + 40.0, first.1 + 20.0),
    )
    .unwrap();
    assert!(g.err.is_some());
    // Touching: directly under the first breadboard (18 cells tall), same x.
    let spec0 = p.breadboard(0).unwrap().clone();
    let (_, h0) = spec0.size_cells();
    let under = pinboard_core::circuit::breadboard::BreadboardSpec::new(9, BreadboardPreset::Mini)
        .at(
            GridPos::new(spec0.origin_cell.x, spec0.origin_cell.y + h0 as i32),
            0,
        );
    assert!(p.check_breadboard(&b, &under, None).is_ok());
    let inside = under.clone().at(
        GridPos::new(spec0.origin_cell.x, spec0.origin_cell.y + h0 as i32 - 1),
        0,
    );
    assert!(p.check_breadboard(&b, &inside, None).is_err());
    // Rotating into a neighbour is refused and leaves the pose alone.
    let id = place(
        &mut p,
        &mut ed,
        &b,
        BreadboardPreset::Half,
        GridPos::new(30, 30),
    )
    .unwrap();
    let o = p.breadboard(id).unwrap().origin_cell;
    let blocker =
        pinboard_core::circuit::breadboard::BreadboardSpec::new(7, BreadboardPreset::Full)
            .at(GridPos::new(o.x, o.y + 16), 0);
    p.breadboards.push(blocker);
    let rev = p.revision();
    breadboards::rotate(&mut p, &mut ed, &b, id);
    assert_eq!(p.breadboard(id).unwrap().rotation, 0, "rotation refused");
    assert_eq!(p.revision(), rev);
    assert!(ed
        .message
        .as_deref()
        .is_some_and(|m| m.contains("cannot rotate")));
}

#[test]
fn delete_breadboard_cascades_parts_and_wires_and_undo_restores() {
    let b = uno();
    let l = lib();
    let mut p = Project::default_for("uno", &b);
    let mut ed = Editor::default();
    let id = place(
        &mut p,
        &mut ed,
        &b,
        BreadboardPreset::Half,
        GridPos::new(30, 30),
    )
    .unwrap();
    let mut led = PlacedPart::new("led1", "led", Hole::strip('b', 3), Rotation::R0);
    led.origin.0 = id;
    p.add_part(led);
    p.add_part(PlacedPart::new(
        "r0",
        "resistor",
        Hole::strip('b', 3),
        Rotation::R0,
    ));
    p.add_wire(Node::BoardPin("D13".into()), hole(id, 'a', 3))
        .unwrap();
    p.add_wire(hole(0, 'a', 1), hole(0, 'a', 2)).unwrap();
    p.set_wire_color(0, 4);
    assert_eq!(p.wire_color(0), 4);
    ed.selection = Selection::Breadboard(id);
    breadboards::delete(&mut p, &mut ed, id);
    assert_eq!(p.components.len(), 1, "only the part on bb0 stays");
    assert_eq!(p.wires.len(), 1);
    assert!(
        p.wire_colors.is_empty(),
        "colour entries are pruned with their wire"
    );
    assert!(p.to_circuit_spec(&l).is_ok());
    assert!(ed.history.undo(&mut p));
    assert_eq!(
        (p.breadboards.len(), p.components.len(), p.wires.len()),
        (2, 2, 2)
    );
    assert_eq!(p.wire_color(0), 4, "undo restores the colour too");
}

#[test]
fn occupancy_and_ghost_reasons_per_breadboard() {
    let b = uno();
    let l = lib();
    let mut p = Project::default_for("uno", &b);
    let mut ed = Editor::default();
    let id = place(
        &mut p,
        &mut ed,
        &b,
        BreadboardPreset::Half,
        GridPos::new(30, 30),
    )
    .unwrap();
    // An LED at b3/b4 of the FIRST breadboard.
    p.add_part(PlacedPart::new(
        "led1",
        "led",
        Hole::strip('b', 3),
        Rotation::R0,
    ));
    let led = l.get("led").unwrap();
    let at = |bb: usize, h: Hole| p.hole_pos_mm(bb, h).unwrap();
    // Same hole on bb0: occupied, with the part named.
    let g = parts::ghost(
        &p,
        &l,
        led,
        Rotation::R0,
        at(0, Hole::strip('b', 3)),
        parts::DROP_REACH_MM,
        None,
    )
    .unwrap();
    assert!(!g.check.ok());
    let why = parts::reason(g.check.error.as_ref().unwrap());
    assert!(why.contains("led1"), "{why}");
    // Same hole name on the second breadboard: free.
    let g = parts::ghost(
        &p,
        &l,
        led,
        Rotation::R0,
        at(id, Hole::strip('b', 3)),
        parts::DROP_REACH_MM,
        None,
    )
    .unwrap();
    assert_eq!(g.bb, id);
    assert!(g.check.ok(), "{:?}", g.check.error);
    // Off the end of the board: out of bounds reason.
    let last = Hole::strip('b', 30);
    let g = parts::ghost(
        &p,
        &l,
        led,
        Rotation::R0,
        at(id, last),
        parts::DROP_REACH_MM,
        None,
    )
    .unwrap();
    let why = parts::reason(g.check.error.as_ref().unwrap());
    assert!(why.contains("off the breadboard"), "{why}");
    // Nowhere near a hole: no ghost at all.
    assert!(parts::ghost(
        &p,
        &l,
        led,
        Rotation::R0,
        (-400.0, -400.0),
        parts::DROP_REACH_MM,
        None
    )
    .is_none());
    // Committing puts the part on the breadboard under the cursor.
    let g = parts::ghost(
        &p,
        &l,
        led,
        Rotation::R0,
        at(id, Hole::strip('c', 5)),
        parts::DROP_REACH_MM,
        None,
    )
    .unwrap();
    parts::commit(&mut p, &mut ed, "led", Rotation::R0, &g);
    assert_eq!(p.part("led2").unwrap().origin.0, id);
}

#[test]
fn dragging_a_part_to_another_breadboard_and_rotating_with_it() {
    let b = uno();
    let l = lib();
    let mut p = Project::default_for("uno", &b);
    let mut ed = Editor::default();
    let id = place(
        &mut p,
        &mut ed,
        &b,
        BreadboardPreset::Half,
        GridPos::new(30, 30),
    )
    .unwrap();
    p.add_part(PlacedPart::new(
        "r1",
        "resistor",
        Hole::strip('c', 5),
        Rotation::R0,
    ));
    let p0 = parts::part_origin_mm(&p, "r1").unwrap();
    ed.moving = Some(Moving {
        id: "r1".into(),
        grab_mm: (0.0, 0.0),
        recorded: false,
    });
    let m = ed.moving.clone().unwrap();
    let target = p.hole_pos_mm(id, Hole::strip('d', 9)).unwrap();
    parts::drag_move(&mut p, &l, &mut ed, &m, target);
    assert_eq!(p.part("r1").unwrap().origin, (id, Hole::strip('d', 9)));
    assert_ne!(parts::part_origin_mm(&p, "r1").unwrap(), p0);
    // Rotating the breadboard keeps the part on it, drawn turned with it.
    breadboards::rotate(&mut p, &mut ed, &b, id);
    assert_eq!(p.part("r1").unwrap().origin.0, id);
    let spec = p.to_circuit_spec(&l).unwrap();
    assert!(spec.components[0].holes.iter().all(|h| h.0 == id));
    // The body hit test follows the rotated geometry.
    let centre = parts::part_origin_mm(&p, "r1").unwrap();
    assert_eq!(parts::part_at(&p, &l, centre), Some("r1".into()));
}

#[test]
fn json_round_trip_with_three_breadboards() {
    let b = uno();
    let l = lib();
    let mut p = Project::default_for("uno", &b);
    let mut ed = Editor::default();
    place(
        &mut p,
        &mut ed,
        &b,
        BreadboardPreset::Half,
        GridPos::new(30, 30),
    )
    .unwrap();
    p.add_breadboard(&b, BreadboardPreset::Mini, GridPos::new(-30, 0), 3)
        .unwrap();
    assert_eq!(p.breadboards.len(), 3);
    let mut part = PlacedPart::new("led1", "led", Hole::strip('a', 2), Rotation::R90);
    part.origin.0 = 2;
    p.add_part(part);
    p.add_wire(Node::BoardPin("D13".into()), hole(2, 'a', 2))
        .unwrap();
    p.add_wire(hole(1, 'a', 1), hole(2, 'b', 1)).unwrap();
    p.set_wire_color(1, 7);
    let json = serde_json::to_string(&p).unwrap();
    let back: Project = serde_json::from_str(&json).unwrap();
    assert_eq!(back, p);
    assert_eq!(back.wire_color(1), 7);
    assert!(back.to_circuit_spec(&l).is_ok());
    // A project file saved before wire colours existed still loads (default colours).
    let mut v: serde_json::Value = serde_json::from_str(&json).unwrap();
    v.as_object_mut().unwrap().remove("wire_colors");
    let old: Project = serde_json::from_value(v).unwrap();
    assert_eq!(old.wire_color(1), 1 % WIRE_COLORS.len());
}

/// R3 end to end: a wire from header pin D13 to a hole on a SECOND breadboard, LED plus
/// resistor there, GND wired from the header; the solver lights the LED when D13 is high.
#[test]
fn wire_from_header_pin_to_second_breadboard_lights_an_led() {
    let b = uno();
    let l = lib();
    let mut p = Project::default_for("uno", &b);
    let mut ed = Editor::default();
    let id = place(
        &mut p,
        &mut ed,
        &b,
        BreadboardPreset::Half,
        GridPos::new(30, 30),
    )
    .unwrap();
    let mut led = PlacedPart::new("led1", "led", Hole::strip('b', 10), Rotation::R0);
    led.origin.0 = id;
    let mut r = PlacedPart::new("r1", "resistor", Hole::strip('c', 11), Rotation::R0);
    r.origin.0 = id;
    r.resistance_ohm = Some(220.0);
    p.add_part(led);
    p.add_part(r);
    // Resolve the endpoints through the wire tool's own hit test, at a normal zoom.
    let v = View {
        origin: (40.0, 30.0),
        scale: 6.0,
    };
    let wire_between = |from: view::Pt, to: view::Pt, p: &mut Project, ed: &mut Editor| {
        let a = view::resolve_wire_endpoint(&v, &b, p, from).expect("start endpoint");
        wires::click(p, ed, Some(&a));
        let e = view::resolve_wire_endpoint(&v, &b, p, to).expect("end endpoint");
        wires::click(p, ed, Some(&e));
    };
    let screen_pin = |name: &str, p: &Project| {
        v.to_screen(view::board_pin_mm(&b, p.board_origin_mm(), name).unwrap())
    };
    let screen_hole = |bb: usize, h: Hole, p: &Project| v.to_screen(p.hole_pos_mm(bb, h).unwrap());
    // D13 -> a10 (the LED column) and GND -> bottom minus rail of bb1 -> resistor end a14.
    let (d13, gnd) = (screen_pin("D13", &p), screen_pin("GND", &p));
    let (a10, a14) = (
        screen_hole(id, Hole::strip('a', 10), &p),
        screen_hole(id, Hole::strip('a', 15), &p),
    );
    let rail = screen_hole(id, Hole::rail(RailSide::Bottom, Polarity::Minus, 0), &p);
    wire_between(
        (d13.0 + 3.0, d13.1 - 2.0),
        (a10.0 + 2.0, a10.1),
        &mut p,
        &mut ed,
    );
    wire_between((gnd.0, gnd.1 + 2.0), rail, &mut p, &mut ed);
    let rail3 = screen_hole(id, Hole::rail(RailSide::Bottom, Polarity::Minus, 3), &p);
    wire_between(a14, rail3, &mut p, &mut ed);
    assert_eq!(p.wires.len(), 3, "{:?}", ed.message);
    assert_eq!(p.wires[0].a, Node::BoardPin("D13".into()));
    assert_eq!(p.wires[0].b, hole(id, 'a', 10));
    assert!(p.validate(&l, &b).is_empty(), "{:?}", p.validate(&l, &b));
    let spec = p.to_circuit_spec(&l).unwrap();
    let mut c = Circuit::build(&b, &p.instance_library(&l), &spec).unwrap();
    let d13 = b.pins.iter().find(|q| q.name == "D13").unwrap().digital as u8;
    let mut pins = PinBus::new(70);
    pins.set_mcu(d13, true, true, false);
    c.update(&mut pins).unwrap();
    assert!(
        c.state().unwrap().led_brightness["led1"] > 0.5,
        "LED lit when D13 is high"
    );
    pins.set_mcu(d13, true, false, false);
    c.update(&mut pins).unwrap();
    assert!(
        c.state().unwrap().led_brightness["led1"] < 0.01,
        "LED dark when D13 is low"
    );
    // The net label of the hovered pin names the wired board pins.
    let label = wires::net_label(&p, &l, &b, &Node::BoardPin("D13".into()));
    assert_eq!(label.as_deref(), Some("net: D13"));
}

#[test]
fn wire_tool_clicks_start_end_cancel_and_reject_duplicates() {
    let b = uno();
    let mut p = Project::default_for("uno", &b);
    let mut ed = Editor::default();
    let v = View {
        origin: (10.0, 10.0),
        scale: 8.0,
    };
    let s = v.to_screen(view::board_pin_mm(&b, p.board_origin_mm(), "D2").unwrap());
    let e = view::resolve_wire_endpoint(&v, &b, &p, s).unwrap();
    wires::click(&mut p, &mut ed, None);
    assert!(ed.wire_start.is_none(), "click on nothing starts nothing");
    wires::click(&mut p, &mut ed, Some(&e));
    assert_eq!(ed.wire_start, Some(Node::BoardPin("D2".into())));
    // Ending on the same pin is rejected and keeps the wire open.
    wires::click(&mut p, &mut ed, Some(&e));
    assert!(ed.message.is_some() && ed.wire_start.is_some());
    assert!(p.wires.is_empty());
}

#[test]
fn pick_orders_parts_wires_breadboards() {
    let b = uno();
    let l = lib();
    let mut p = Project::default_for("uno", &b);
    p.add_part(PlacedPart::new(
        "r1",
        "resistor",
        Hole::strip('c', 5),
        Rotation::R0,
    ));
    p.add_wire(hole(0, 'a', 20), hole(0, 'a', 30)).unwrap();
    let v = View::default();
    let part = p.hole_pos_mm(0, Hole::strip('c', 7)).unwrap();
    assert_eq!(pick(&p, &l, &b, part, &v), Pick::Part("r1".into()));
    let w = p.hole_pos_mm(0, Hole::strip('a', 25)).unwrap();
    assert_eq!(pick(&p, &l, &b, w, &v), Pick::Wire(0));
    let body = p.hole_pos_mm(0, Hole::strip('j', 40)).unwrap();
    assert_eq!(pick(&p, &l, &b, body, &v), Pick::Breadboard(0));
    assert_eq!(pick(&p, &l, &b, (-300.0, -300.0), &v), Pick::Nothing);
    assert_eq!(pick(&p, &l, &b, (f64::NAN, 0.0), &v), Pick::Nothing);
}

#[test]
fn history_step_drops_selection() {
    let mut ed = Editor::default();
    let mut p = Project::default();
    ed.history.record(&p);
    p.add_wire(Node::BoardPin("D2".into()), Node::BoardPin("D3".into()))
        .unwrap();
    ed.selection = Selection::Wire(0);
    assert!(ed.history.undo(&mut p));
    after_history_step(&mut ed);
    assert_eq!(ed.selection, Selection::None);
    ed.selection = Selection::Wire(0);
    assert!(ed.history.redo(&mut p));
    after_history_step(&mut ed);
    assert_eq!(ed.selection, Selection::None);
    // Removing an unknown breadboard changes nothing.
    assert!(!p.remove_breadboard(BreadboardId(99)));
}
