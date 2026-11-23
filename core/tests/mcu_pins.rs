use pinboard_core::mcu::PinBus;

const PIN: u8 = 9; // Uno OC1A

#[test]
fn override_beats_port_only_while_ddr_output() {
    let mut p = PinBus::new(20);
    p.set_mcu(PIN, true, false, false); // output, PORT low
    assert!(!p.read_pin(PIN));
    p.set_override(PIN, Some(true)); // timer drives high
    assert!(p.read_pin(PIN), "override beats PORT level");

    p.set_mcu(PIN, false, false, false); // DDR cleared: input
    p.set_override(PIN, Some(true));
    assert!(!p.read_pin(PIN), "override ignored while DDR is input");
    assert_eq!(p.pin(PIN).unwrap().override_level, Some(true));
}

#[test]
fn releasing_restores_port_level() {
    let mut p = PinBus::new(20);
    p.set_mcu(PIN, true, true, false);
    p.set_override(PIN, Some(false));
    assert!(!p.read_pin(PIN));
    p.set_override(PIN, None);
    assert!(p.read_pin(PIN), "PORT level applies again");
}

#[test]
fn events_only_on_effective_change() {
    let mut p = PinBus::new(20);
    p.set_mcu(PIN, true, false, false);
    p.drain_events();

    p.set_override(PIN, Some(false)); // same as PORT: no change
    assert!(p.drain_events().is_empty());
    p.set_override(PIN, Some(true)); // changes
    p.set_override(PIN, Some(true)); // unchanged
    p.set_override(PIN, None); // back to PORT low: changes
    p.set_override(PIN, None); // unchanged
    let ev = p.drain_events();
    assert_eq!(ev.len(), 2);
    assert_eq!((ev[0].pin, ev[0].driven), (PIN, Some(true)));
    assert_eq!(ev[1].driven, Some(false));

    // Overriding an input pin logs nothing; enabling DDR exposes the override level.
    p.set_mcu(PIN, false, false, false);
    p.drain_events();
    p.set_override(PIN, Some(true));
    assert!(p.drain_events().is_empty());
    p.set_mcu(PIN, true, false, false);
    let ev = p.drain_events();
    assert_eq!(ev.len(), 1);
    assert_eq!(
        ev[0].driven,
        Some(true),
        "DDR set while override active drives override level"
    );
}

#[test]
fn port_writes_do_not_fight_active_override() {
    let mut p = PinBus::new(20);
    p.set_mcu(PIN, true, false, false);
    p.set_override(PIN, Some(true));
    p.drain_events();
    p.set_mcu(PIN, true, true, false); // PORT change under override: effective unchanged
    assert!(p.drain_events().is_empty());
    assert!(p.read_pin(PIN));
    p.set_mcu(PIN, true, false, false);
    assert!(p.read_pin(PIN));
}

#[test]
fn out_of_range_pin_is_ignored() {
    let mut p = PinBus::new(20);
    p.set_override(20, Some(true));
    p.set_override(255, None);
    assert!(!p.read_pin(20));
    assert!(p.pin(20).is_none());
    assert!(p.drain_events().is_empty());
}

#[test]
fn reset_clears_overrides_and_keeps_external_levels() {
    let mut p = PinBus::new(20);
    p.set_mcu(PIN, true, false, false);
    p.set_override(PIN, Some(true));
    p.set_external(3, Some(true));
    p.reset();
    assert_eq!(p.pin(PIN).unwrap().override_level, None);
    assert!(!p.read_pin(PIN));
    assert!(p.read_pin(3), "external level survives reset");
    assert!(p.drain_events().is_empty());
}
