//! Several breadboards in one circuit: independent nets, cross wires, rails, placement, migration.
use pinboard_core::circuit::component_loader::ComponentLibrary;
use pinboard_core::circuit::netlist::{NetlistError, NetlistSpec};
use pinboard_core::circuit::{
    Breadboard, BreadboardId, BreadboardPreset, BreadboardSpec, Circuit, CircuitError, CircuitSpec,
    GridError, GridPos, Hole, Netlist, Node, PlacedComponent, Polarity, RailSide, Workspace,
};

fn h(bb: usize, c: char, r: u32) -> Node {
    Node::Hole {
        breadboard: bb,
        hole: Hole::strip(c, r),
    }
}
fn two() -> Netlist {
    let mut n = Netlist::new();
    n.add_breadboard_spec(BreadboardSpec::new(0, BreadboardPreset::Full))
        .unwrap();
    n.add_breadboard_spec(BreadboardSpec::new(7, BreadboardPreset::Mini))
        .unwrap();
    n
}
fn lib() -> ComponentLibrary {
    ComponentLibrary::scan(format!("{}/../components", env!("CARGO_MANIFEST_DIR"))).unwrap()
}
fn uno() -> pinboard_core::board::Board {
    pinboard_core::board::Board::load(format!(
        "{}/../boards/uno/board.toml",
        env!("CARGO_MANIFEST_DIR")
    ))
    .unwrap()
}

#[test]
fn strips_are_independent_and_wires_join() {
    let mut n = two();
    assert!(n.same_net(&h(0, 'a', 1), &h(0, 'e', 1)));
    assert!(n.same_net(&h(7, 'a', 1), &h(7, 'e', 1)));
    assert!(!n.same_net(&h(0, 'a', 1), &h(7, 'a', 1)));
    n.add_wire(h(0, 'a', 1), h(7, 'a', 1)).unwrap();
    assert!(n.same_net(&h(0, 'e', 1), &h(7, 'e', 1)));
    assert!(!n.same_net(&h(0, 'f', 1), &h(7, 'e', 1)));
    assert_eq!(
        n.add_wire(h(0, 'a', 1), h(3, 'a', 1)),
        Err(NetlistError::UnknownBreadboard(3))
    );
    // Mini has 17 rows and no rails.
    assert!(n.add_wire(h(7, 'a', 1), h(7, 'a', 18)).is_err());
    let rail = Node::Hole {
        breadboard: 7,
        hole: Hole::rail(RailSide::Top, Polarity::Plus, 0),
    };
    assert!(n.add_wire(h(7, 'a', 1), rail).is_err());
    assert_eq!(
        n.add_breadboard_spec(BreadboardSpec::new(7, BreadboardPreset::Half)),
        Err(NetlistError::DuplicateBreadboard(7))
    );
}

#[test]
fn rails_per_breadboard() {
    let (t, p) = (RailSide::Top, Polarity::Plus);
    let r = |bb, i| Node::Hole {
        breadboard: bb,
        hole: Hole::rail(t, p, i),
    };
    let mut n = Netlist::new();
    for id in 0..2 {
        n.add_breadboard_spec(BreadboardSpec::new(id, BreadboardPreset::Half))
            .unwrap();
    }
    assert!(n.same_net(&r(0, 0), &r(0, 24)));
    assert!(!n.same_net(&r(0, 0), &r(1, 0)));
}

#[test]
fn preset_counts_and_names() {
    let all = BreadboardPreset::all();
    assert_eq!(all[0].display_name(), "Breadboard 830");
    assert_eq!(all[0].build().hole_count(), 830);
    assert_eq!(all[1].display_name(), "Breadboard 400");
    assert_eq!(all[1].build().hole_count(), 400);
    assert_eq!(all[3].display_name(), "Breadboard 170");
    assert_eq!(all[3].build().hole_count(), 170);
    assert_eq!(Breadboard::mini().rows, 17);
    assert_eq!(Breadboard::mini().size_cells(), (18, 15));
}

#[test]
fn legs_must_share_a_breadboard_unless_jumper() {
    let spec = |component: &str, bb1: usize| CircuitSpec {
        breadboards: vec![
            BreadboardSpec::new(0, BreadboardPreset::Full),
            BreadboardSpec::new(1, BreadboardPreset::Full),
        ],
        wires: vec![],
        components: vec![PlacedComponent {
            id: "p1".into(),
            component: component.into(),
            holes: vec![(0, Hole::strip('b', 1)), (bb1, Hole::strip('b', 5))],
        }],
    };
    assert_eq!(
        Circuit::build(&uno(), &lib(), &spec("resistor", 1)).err(),
        Some(CircuitError::LegsOnDifferentBreadboards("p1".into()))
    );
    assert!(Circuit::build(&uno(), &lib(), &spec("resistor", 0)).is_ok());
    // The jumper component may bridge breadboards.
    assert!(Circuit::build(&uno(), &lib(), &spec("jumper", 1)).is_ok());
}

#[test]
fn overlap_between_breadboards_and_board() {
    let mut w = Workspace::new();
    w.place_board_size(GridPos::new(0, 0), 68.58, 53.34)
        .unwrap();
    let a = BreadboardSpec::new(0, BreadboardPreset::Half).at(GridPos::new(27, 0), 0);
    assert_eq!(w.place_spec(a).unwrap(), 0);
    let b = BreadboardSpec::new(1, BreadboardPreset::Half).at(GridPos::new(40, 10), 0);
    assert!(matches!(w.place_spec(b), Err(GridError::Overlap { .. })));
    // Touching below is fine.
    let b = BreadboardSpec::new(1, BreadboardPreset::Half).at(GridPos::new(27, 18), 0);
    assert_eq!(w.place_spec(b.clone()).unwrap(), 1);
    // Rotated half: 31x18 becomes 18x31.
    let r = BreadboardSpec::new(2, BreadboardPreset::Half).at(GridPos::new(58, 0), 1);
    assert_eq!(r.size_cells(), (18, 31));
    assert_eq!(w.place_spec(r).unwrap(), 2);
    let r2 = BreadboardSpec::new(3, BreadboardPreset::Half).at(GridPos::new(50, 0), 1);
    assert!(w.check_spec(&r2, None).is_err());
    // A moved breadboard ignores itself.
    assert!(w.check_spec(&b, Some(BreadboardId(1))).is_ok());
    assert_eq!(w.index_of(BreadboardId(2)), Some(2));
}

#[test]
fn hole_mm_with_origin_and_rotation() {
    let bb = Breadboard::half(); // 31 x 18 cells
    let hole = Hole::strip('a', 1); // cell (1, 3)
    let p = |q| bb.hole_mm_at(GridPos::new(10, 20), q, hole).unwrap();
    let c = |x: f64, y: f64| ((10.0 + x) * 2.54, (20.0 + y) * 2.54);
    assert_eq!(p(0), c(1.0, 3.0));
    assert_eq!(p(1), c(14.0, 1.0));
    assert_eq!(p(2), c(29.0, 14.0));
    assert_eq!(p(3), c(3.0, 29.0));
    assert_eq!(p(4), p(0));
    let o = GridPos::new(0, 0);
    assert_eq!(bb.hole_mm_at(o, 0, Hole::strip('k', 1)), None);
    assert_eq!(bb.hole_mm_at(o, 255, Hole::strip('a', 99)), None);
}

#[test]
fn old_circuit_spec_loads_as_breadboard_zero() {
    let old = r#"{
      "breadboards":[{"name":"full-830","rows":63,"rail_len":50,"rails_split":false}],
      "wires":[{"a":{"BoardPin":"D13"},"b":{"Hole":{"breadboard":0,"hole":{"Strip":{"col":"a","row":10}}}}}],
      "components":[{"id":"r1","component":"resistor","holes":[[0,{"Strip":{"col":"b","row":1}}],[0,{"Strip":{"col":"b","row":5}}]]}]
    }"#;
    let spec: CircuitSpec = serde_json::from_str(old).unwrap();
    assert_eq!(spec.breadboards.len(), 1);
    assert_eq!(spec.breadboards[0].id, BreadboardId(0));
    assert_eq!(spec.breadboards[0].preset, BreadboardPreset::Full);
    assert_eq!(spec.breadboards[0].origin_cell, GridPos::new(0, 0));
    assert!(Circuit::build(&uno(), &lib(), &spec).is_ok());
    let json = serde_json::to_string(&spec).unwrap();
    let again: CircuitSpec = serde_json::from_str(&json).unwrap();
    assert_eq!(again, spec);
    let one = CircuitSpec::single_breadboard(&Breadboard::half(), vec![], vec![]);
    assert_eq!(one.breadboards[0].preset, BreadboardPreset::Half);
    let old_ns = r#"{"breadboards":[{"name":"x","rows":5,"rail_len":2,"rails_split":false}],
      "board_pins":[],"wires":[],"legs":[]}"#;
    let ns: NetlistSpec = serde_json::from_str(old_ns).unwrap();
    assert!(matches!(
        ns.breadboards[0].preset,
        BreadboardPreset::Custom { rows: 5, .. }
    ));
}
