use pinboard_core::circuit::breadboard::{Breadboard, Hole, Polarity, RailSide};
use pinboard_core::circuit::grid::{snap, GridError, GridPos, Workspace, MAX_CELL, PITCH_MM};
use pinboard_core::circuit::netlist::{
    board_pin_names, NetlistError, NetlistSpec, Node, PinRef, Pinned,
};
use pinboard_core::circuit::Netlist;

fn h(c: char, r: u32) -> Node {
    Node::Hole {
        breadboard: 0,
        hole: Hole::strip(c, r),
    }
}
fn rail(side: RailSide, pol: Polarity, i: u32) -> Node {
    Node::Hole {
        breadboard: 0,
        hole: Hole::rail(side, pol, i),
    }
}
fn nl(bb: Breadboard) -> Netlist {
    let mut n = Netlist::new();
    n.add_breadboard(bb);
    n
}

#[test]
fn strip_connectivity() {
    let n = nl(Breadboard::full());
    assert!(n.same_net(&h('a', 1), &h('e', 1)));
    assert!(n.same_net(&h('f', 1), &h('j', 1)));
    assert!(!n.same_net(&h('e', 1), &h('f', 1)));
    assert!(!n.same_net(&h('a', 1), &h('a', 2)));
}

#[test]
fn rails_continuous_and_split() {
    let (t, p) = (RailSide::Top, Polarity::Plus);
    let n = nl(Breadboard::full());
    assert!(n.same_net(&rail(t, p, 0), &rail(t, p, 49)));
    assert!(!n.same_net(&rail(t, p, 0), &rail(t, Polarity::Minus, 0)));
    let s = nl(Breadboard::full_split());
    assert!(s.same_net(&rail(t, p, 0), &rail(t, p, 24)));
    assert!(!s.same_net(&rail(t, p, 24), &rail(t, p, 25)));
    assert!(s.same_net(&rail(t, p, 25), &rail(t, p, 49)));
}

#[test]
fn wire_connects_strips() {
    let mut n = nl(Breadboard::full());
    n.add_wire(h('a', 1), h('a', 10)).unwrap();
    assert!(n.same_net(&h('c', 1), &h('e', 10)));
    assert!(!n.same_net(&h('c', 1), &h('f', 10)));
    assert!(n.add_wire(h('a', 1), h('z', 1)).is_err());
    assert!(n.add_wire(h('a', 1), h('a', 64)).is_err());
}

#[test]
fn two_legs_one_hole_rejected() {
    let mut n = nl(Breadboard::half());
    n.insert_leg(PinRef::new("R1", "1"), 0, Hole::strip('a', 1))
        .unwrap();
    let e = n
        .insert_leg(PinRef::new("R2", "1"), 0, Hole::strip('a', 1))
        .unwrap_err();
    assert!(matches!(e, NetlistError::HoleOccupied { .. }));
    n.insert_leg(PinRef::new("R2", "1"), 0, Hole::strip('b', 1))
        .unwrap();
}

struct R(Vec<PinRef>);
impl Pinned for R {
    fn pins(&self) -> &[PinRef] {
        &self.0
    }
}

#[test]
fn board_pin_through_jumper_to_resistor() {
    let mut n = nl(Breadboard::full());
    n.add_board_pin("D13");
    n.add_board_pin("GND");
    n.add_wire(Node::BoardPin("D13".into()), h('a', 5)).unwrap();
    let r = R(vec![PinRef::new("R1", "1"), PinRef::new("R1", "2")]);
    n.insert_component(&r, &[(0, Hole::strip('c', 5)), (0, Hole::strip('f', 8))])
        .unwrap();
    let d13 = Node::BoardPin("D13".into());
    assert!(n.same_net(&d13, &Node::Pin(PinRef::new("R1", "1"))));
    assert!(!n.same_net(&d13, &Node::Pin(PinRef::new("R1", "2"))));
    let gnd = n.named_net("GND").unwrap();
    assert_eq!(n.power_names(gnd), vec!["GND".to_string()]);
    let r2 = R(vec![PinRef::new("R2", "1"), PinRef::new("R2", "2")]);
    assert!(n
        .insert_component(&r2, &[(0, Hole::strip('d', 20)), (0, Hole::strip('c', 5))])
        .is_err());
    assert_eq!(n.spec().legs.len(), 2);
    assert!(n
        .insert_component(&r2, &[(0, Hole::strip('d', 20))])
        .is_err());
}

#[test]
fn point_counts() {
    assert_eq!(Breadboard::full().hole_count(), 830);
    assert_eq!(Breadboard::half().hole_count(), 400);
    assert_eq!(Breadboard::full().holes().len(), 830);
    assert_eq!(Breadboard::half().holes().len(), 400);
}

#[test]
fn nets_are_stable() {
    let mut n = nl(Breadboard::half());
    n.add_wire(h('a', 1), h('a', 2)).unwrap();
    let a = n.nets();
    assert_eq!(a, n.nets());
    let id = n.net_of(&h('a', 1)).unwrap();
    assert!(a[id].members.contains(&h('e', 2)));
}

#[test]
fn snapping() {
    assert_eq!(snap(0.0, 0.0).unwrap(), GridPos::new(0, 0));
    assert_eq!(snap(1.26, 1.28).unwrap(), GridPos::new(0, 1));
    assert_eq!(snap(1.27, -1.27).unwrap(), GridPos::new(1, -1));
    assert_eq!(snap(2.54, 3.81).unwrap(), GridPos::new(1, 2));
    assert_eq!(snap(f64::NAN, 0.0), Err(GridError::NonFinite));
    assert_eq!(snap(0.0, f64::INFINITY), Err(GridError::NonFinite));
    assert_eq!(snap(1e30, 0.0), Err(GridError::OutOfRange));
}

#[test]
fn overlap_errors() {
    let mut w = Workspace::new();
    w.place_board_size(GridPos::new(0, 0), 68.58, 53.34)
        .unwrap();
    let bb = Breadboard::half();
    assert!(matches!(
        w.place_breadboard(GridPos::new(10, 10), &bb),
        Err(GridError::Overlap { .. })
    ));
    assert_eq!(w.place_breadboard(GridPos::new(27, 0), &bb).unwrap(), 0);
    assert!(matches!(
        w.place_breadboard(GridPos::new(30, 5), &bb),
        Err(GridError::Overlap { .. })
    ));
    assert_eq!(
        w.place_board_size(GridPos::new(100, 0), 10.0, 10.0),
        Err(GridError::BoardAlreadyPlaced)
    );
    assert_eq!(
        Workspace::new().place_board_size(GridPos::new(0, 0), f64::NAN, 1.0),
        Err(GridError::NonFinite)
    );
    assert_eq!(
        Workspace::new().place_board_size(GridPos::new(i32::MAX, 0), 1.0, 1.0),
        Err(GridError::OutOfRange)
    );
}

#[test]
fn centre_gap_is_three_pitches() {
    let bb = Breadboard::full();
    let e = bb.hole_mm(Hole::strip('e', 1)).unwrap();
    let f = bb.hole_mm(Hole::strip('f', 1)).unwrap();
    assert!((f.1 - e.1 - 3.0 * PITCH_MM).abs() < 1e-9);
    assert_eq!(bb.hole_cell(Hole::strip('f', 1)), Some((1, 10)));
    assert_eq!(bb.hole_cell(Hole::strip('j', 1)), Some((1, 14)));
    assert_eq!(
        bb.hole_cell(Hole::rail(RailSide::Bottom, Polarity::Minus, 0)),
        Some((7, 16))
    );
    assert_eq!(
        bb.hole_cell(Hole::rail(RailSide::Bottom, Polarity::Plus, 0)),
        Some((7, 17))
    );
    assert_eq!(bb.size_cells().1, 18);
}

#[test]
fn breadboard_height_blocks_vertical_overlap() {
    let mut w = Workspace::new();
    let bb = Breadboard::half();
    w.place_breadboard(GridPos::new(40, 0), &bb).unwrap();
    assert!(matches!(
        w.place_breadboard(GridPos::new(40, 17), &bb),
        Err(GridError::Overlap { .. })
    ));
    assert_eq!(w.place_breadboard(GridPos::new(40, 18), &bb).unwrap(), 1);
}

#[test]
fn origin_out_of_range_does_not_panic() {
    let uno = pinboard_core::board::Board::load(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../boards/uno/board.toml"
    ))
    .unwrap();
    let bb = Breadboard::half();
    let bad = [
        GridPos::new(i32::MIN, 0),
        GridPos::new(i32::MAX, 0),
        GridPos::new(0, i32::MIN),
        GridPos::new(0, i32::MAX),
        GridPos::new(-MAX_CELL - 1, 0),
    ];
    for o in bad {
        let mut w = Workspace::new();
        assert_eq!(w.place_board(o, &uno), Err(GridError::OutOfRange));
        let mut w = Workspace::new();
        assert_eq!(w.place_breadboard(o, &bb), Err(GridError::OutOfRange));
    }
    let mut w = Workspace::new();
    assert!(w
        .place_breadboard(GridPos::new(-MAX_CELL, MAX_CELL), &bb)
        .is_ok());
}

#[test]
fn serde_round_trip() {
    let mut n = nl(Breadboard::full_split());
    n.add_board_pin("5V");
    n.add_wire(
        Node::BoardPin("5V".into()),
        rail(RailSide::Top, Polarity::Plus, 0),
    )
    .unwrap();
    n.insert_leg(PinRef::new("R1", "1"), 0, Hole::strip('a', 3))
        .unwrap();
    let json = serde_json::to_string(n.spec()).unwrap();
    let spec: NetlistSpec = serde_json::from_str(&json).unwrap();
    assert_eq!(&spec, n.spec());
    assert_eq!(spec.build().unwrap().nets(), n.nets());
    let mut w = Workspace::new();
    w.place_breadboard(GridPos::new(1, 2), &Breadboard::half())
        .unwrap();
    let w2: Workspace = serde_json::from_str(&serde_json::to_string(&w).unwrap()).unwrap();
    assert_eq!(w, w2);
}

#[test]
fn board_pin_names_from_uno() {
    let b = pinboard_core::board::Board::load(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../boards/uno/board.toml"
    ))
    .unwrap();
    assert!(!board_pin_names(&b).is_empty());
}
