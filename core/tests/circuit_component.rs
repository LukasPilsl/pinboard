use pinboard_core::circuit::component::{Behavior, Component, LedColor};
use pinboard_core::circuit::component_loader::ComponentLibrary;
use std::fs;
use std::path::{Path, PathBuf};

fn dir() -> String {
    format!("{}/../components", env!("CARGO_MANIFEST_DIR"))
}

fn pin(n: &str, x: f64) -> String {
    format!("[[pins]]\nname='{n}'\nx_mm={x}\ny_mm=0.0\n")
}
const FP: &str = "[footprint]\nwidth_mm=5.0\nheight_mm=2.54\n";
const META: &str = "[component]\nname='r'\ndisplay_name='R'\ncategory='c'\nversion='1'\n";

fn res(pins: &str, behavior: &str) -> String {
    format!("{META}{pins}{FP}[behavior]\n{behavior}\n")
}
fn two() -> String {
    pin("a", 0.0) + &pin("b", 2.54)
}
fn err(s: &str) -> String {
    Component::from_toml_str(s).unwrap_err()
}

#[test]
fn shipped_components_load() {
    let lib = ComponentLibrary::scan(dir()).unwrap();
    assert_eq!(lib.len(), 5);
    for n in ["led", "pushbutton", "resistor", "jumper", "potentiometer"] {
        assert!(lib.get(n).is_some(), "{n}");
    }
    assert!(matches!(
        lib.get("resistor").unwrap().behavior,
        Behavior::Resistor { resistance_ohm } if resistance_ohm == 220.0
    ));
}

#[test]
fn invalid_cases() {
    let ok = res(&two(), "type='resistor'\nresistance_ohm=100.0");
    assert!(Component::from_toml_str(&ok).is_ok());
    assert!(err(&ok.replace("type=", "bogus=1\ntype=")).contains("unknown field"));
    assert!(err(&res(&two(), "type='capacitor'")).contains("unknown variant"));
    assert!(err(&res(&pin("a", 0.0), "type='resistor'\nresistance_ohm=1.0")).contains("2 pins"));
    assert!(err(&res(&two(), "type='resistor'\nresistance_ohm=-5.0")).contains("positive"));
    let dup = pin("a", 0.0) + &pin("a", 2.54);
    assert!(err(&res(&dup, "type='jumper'")).contains("duplicate pin"));
    assert!(err(&res(&two(), "type='custom'")).contains("not supported yet"));
    let custom_extra = res(&two(), "type='custom'\nscript='x.lua'\nfoo=1");
    assert!(err(&custom_extra).contains("not supported yet"));
    assert!(err(&res(&two(), "type='led'\ncolor='red'")).contains("anode"));
}

fn led(extra: &str, color: &str) -> Result<Component, String> {
    let pins = pin("anode", 0.0) + &pin("cathode", 2.54);
    Component::from_toml_str(&res(
        &pins,
        &format!("type='led'\ncolor='{color}'\n{extra}"),
    ))
}

#[test]
fn led_colors_and_defaults() {
    for (c, lo, hi) in [
        ("red", 1.8, 2.2),
        ("yellow", 1.8, 2.4),
        ("green", 1.8, 3.3),
        ("blue", 2.8, 3.4),
        ("white", 2.8, 3.4),
    ] {
        let v = led("", c).unwrap().led_forward_voltage_v().unwrap();
        assert!((lo..=hi).contains(&v), "{c} {v}");
    }
    let l = led("forward_voltage_v=6.0", "red");
    assert!(l.unwrap_err().contains("0.5..=5.0"));
    let b = led("", "blue").unwrap();
    assert!(matches!(
        b.behavior,
        Behavior::Led { color: LedColor::Blue, max_current_ma, series_resistance_ohm, .. }
            if max_current_ma == 20.0 && series_resistance_ohm == 1.0
    ));
}

fn tmp(tag: &str) -> PathBuf {
    let p = std::env::temp_dir().join(format!("pb_comp_{tag}_{}", std::process::id()));
    let _ = fs::remove_dir_all(&p);
    fs::create_dir_all(&p).unwrap();
    p
}

fn write_comp(root: &Path, folder: &str, toml: &str) -> PathBuf {
    let d = root.join(folder);
    fs::create_dir_all(&d).unwrap();
    fs::write(d.join("component.toml"), toml).unwrap();
    d
}

#[test]
fn lenient_and_folder_names() {
    let t = tmp("len");
    let good = res(&two(), "type='jumper'");
    write_comp(&t, "r", &good);
    write_comp(&t, "x", &good); // name 'r' lives in folder 'x'
    write_comp(&t, "c", "junk = 1");
    let (lib, errs) = ComponentLibrary::scan_lenient(&t);
    assert_eq!(lib.len(), 1);
    assert!(lib.get("r").is_some());
    assert_eq!(errs.len(), 2);
    assert!(errs
        .iter()
        .any(|e| e.message == "folder name 'x' must equal component.name 'r'"));
    assert!(errs.iter().all(|e| e.path.ends_with("component.toml")));
    assert_eq!(ComponentLibrary::scan(&t).unwrap_err().len(), 2);
    let _ = fs::remove_dir_all(&t);
}

fn svg_comp(svg: &str) -> String {
    format!(
        "{META}{}[footprint]\nwidth_mm=5.0\nheight_mm=2.54\nsvg='{svg}'\n[behavior]\ntype='jumper'\n",
        two()
    )
}

#[test]
fn svg_lexical_escape_rejected() {
    for svg in ["../x.svg", "/abs.svg"] {
        let t = tmp("svglex");
        fs::create_dir_all(&t).unwrap();
        fs::write(t.join("x.svg"), "<svg/>").unwrap();
        write_comp(&t, "r", &svg_comp(svg));
        let (lib, errs) = ComponentLibrary::scan_lenient(&t);
        assert!(lib.is_empty(), "{svg}");
        assert_eq!(errs.len(), 1, "{svg}");
        assert_eq!(
            errs[0].message, "svg path must stay inside the component folder",
            "{svg}"
        );
        let _ = fs::remove_dir_all(&t);
    }
}

#[cfg(unix)]
#[test]
fn svg_symlink_escape_rejected() {
    let t = tmp("svglink");
    let outside = tmp("svglink_out");
    let secret = outside.join("secret.svg");
    fs::write(&secret, "<svg/>").unwrap();
    let folder = write_comp(&t, "r", &svg_comp("icon.svg"));
    std::os::unix::fs::symlink(&secret, folder.join("icon.svg")).unwrap();
    let (lib, errs) = ComponentLibrary::scan_lenient(&t);
    assert!(lib.is_empty());
    assert_eq!(errs.len(), 1);
    assert_eq!(
        errs[0].message,
        "svg path must stay inside the component folder"
    );
    let _ = fs::remove_dir_all(&t);
    let _ = fs::remove_dir_all(&outside);
}

#[test]
fn upper_bounds_reject_huge_values() {
    let ok = res(&two(), "type='resistor'\nresistance_ohm=1e12");
    assert!(Component::from_toml_str(&ok).is_ok());
    let r = res(&two(), "type='resistor'\nresistance_ohm=1e30");
    assert!(err(&r).contains("resistance_ohm must be at most"));
    let i = led("max_current_ma=1e30", "red");
    assert!(i.unwrap_err().contains("max_current_ma must be at most"));
    let s = led("series_resistance_ohm=1e30", "red");
    assert!(s
        .unwrap_err()
        .contains("series_resistance_ohm must be at most"));
    let pins = pin("a1", 0.0) + &pin("a2", 2.54) + &pin("b1", 5.08) + &pin("b2", 7.62);
    let b = res(&pins, "type='pushbutton'\nbounce_ms=1e30");
    assert!(err(&b).contains("bounce_ms must be at most"));
}
