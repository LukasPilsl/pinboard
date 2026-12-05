//! `[component] mount`: breadboard (default), free (ground only) or any.
use pinboard_core::circuit::component::{Component, Mount};
use pinboard_core::circuit::component_loader::ComponentLibrary;

fn dir() -> String {
    format!("{}/../components", env!("CARGO_MANIFEST_DIR"))
}

fn toml(extra: &str) -> String {
    format!(
        "[component]\nname='r'\ndisplay_name='R'\ncategory='c'\nversion='1'\n{extra}\n\
         [[pins]]\nname='a'\nx_mm=0.0\ny_mm=0.0\n[[pins]]\nname='b'\nx_mm=2.54\ny_mm=0.0\n\
         [footprint]\nwidth_mm=5.0\nheight_mm=2.54\n[behavior]\ntype='resistor'\nresistance_ohm=1.0\n"
    )
}

#[test]
fn mount_mode_parses_defaults_to_breadboard_and_rejects_unknown_values() {
    let mount = |m: &str| Component::from_toml_str(&toml(m)).unwrap().component.mount;
    assert_eq!(mount(""), Mount::Breadboard);
    assert_eq!(mount("mount='breadboard'"), Mount::Breadboard);
    assert_eq!(mount("mount='free'"), Mount::Free);
    assert_eq!(mount("mount='any'"), Mount::Any);
    let err = |m: &str| Component::from_toml_str(&toml(m)).unwrap_err();
    assert!(err("mount='floor'").contains("unknown variant"));
    assert!(err("mount=3").contains("invalid type"));
    // Other unknown keys in [component] are still rejected.
    assert!(err("mounted='free'").contains("unknown field"));
}

#[test]
fn shipped_mount_classification() {
    let lib = ComponentLibrary::scan(dir()).unwrap();
    let free = [
        "battery-9v",
        "battery-2xaa",
        "battery-4xaa",
        "battery-coin-cr2032",
        "power-supply",
    ];
    let any = [
        "servo",
        "dc-motor",
        "hc-sr04",
        "keypad-4x4",
        "joystick",
        "rotary-encoder",
        "buzzer-active",
    ];
    for n in lib.names() {
        let want = if free.contains(&n) {
            Mount::Free
        } else if any.contains(&n) {
            Mount::Any
        } else {
            Mount::Breadboard
        };
        assert_eq!(lib.get(n).unwrap().component.mount, want, "{n}");
    }
    for n in free.iter().chain(any.iter()) {
        assert!(lib.get(n).is_some(), "{n} missing");
    }
}
