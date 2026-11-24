//! Quick start helpers (no UI types): the example list and the Blink demo circuit.
use crate::project::{PlacedPart, Project, Rotation};
use pinboard_core::circuit::breadboard::Hole;
use pinboard_core::circuit::component::LedColor;
use pinboard_core::circuit::component_loader::ComponentLibrary;
use pinboard_core::circuit::netlist::Node;
use std::path::{Path, PathBuf};

/// Hex file suffix per board directory name.
fn suffix(board: &str) -> String {
    format!("_{board}.hex")
}

/// `(label, path)` of `<data>/firmware/out/*_<board>.hex`, sorted by label.
pub fn examples(data_dir: &Path, board: &str) -> Vec<(String, PathBuf)> {
    let suf = suffix(board);
    let Ok(rd) = std::fs::read_dir(data_dir.join("firmware").join("out")) else {
        return Vec::new();
    };
    let mut v: Vec<(String, PathBuf)> = rd
        .filter_map(|e| e.ok())
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            let label = name.strip_suffix(&suf)?.to_string();
            (!label.is_empty()).then(|| (label, e.path()))
        })
        .collect();
    v.sort();
    v
}

pub fn blink_hex(data_dir: &Path, board: &str) -> PathBuf {
    data_dir
        .join("firmware")
        .join("out")
        .join(format!("blink{}", suffix(board)))
}

fn hole(c: char, r: u32) -> Node {
    Node::Hole {
        breadboard: 0,
        hole: Hole::strip(c, r),
    }
}

/// Red LED + 220 ohm from D13 to GND through the breadboard: wire D13 to a10, LED legs b10
/// (anode) / b11, resistor c11..c15, wire a15 to GND. Adds to `project` only if the result
/// builds into a circuit; otherwise leaves it unchanged and returns the reason.
pub fn place_blink_demo(project: &mut Project, lib: &ComponentLibrary) -> Result<(), String> {
    place_led_demo(project, lib, "D13")
}

/// The Blink circuit on any board pin (`pin` is a board pin name such as `D9`).
pub fn place_led_demo(
    project: &mut Project,
    lib: &ComponentLibrary,
    pin: &str,
) -> Result<(), String> {
    let mut p = project.clone();
    let mut led = PlacedPart::new("led1", "led", Hole::strip('b', 10), Rotation::R0);
    led.color = Some(LedColor::Red);
    let mut r = PlacedPart::new("resistor1", "resistor", Hole::strip('c', 11), Rotation::R0);
    r.resistance_ohm = Some(220.0);
    p.add_part(led);
    p.add_part(r);
    p.add_wire(Node::BoardPin(pin.into()), hole('a', 10))
        .map_err(|e| e.to_string())?;
    p.add_wire(Node::BoardPin("GND".into()), hole('a', 15))
        .map_err(|e| e.to_string())?;
    p.to_circuit_spec(lib).map_err(|e| e.to_string())?;
    *project = p;
    Ok(())
}

/// Potentiometer on A0: pins b10 (a), b11 (wiper), b12 (b); a to GND, wiper to A0, b to 5V, so
/// the wiper position 0..1 reads as 0..5 V. Same validation as `place_blink_demo`.
pub fn place_pot_demo(project: &mut Project, lib: &ComponentLibrary) -> Result<(), String> {
    let mut p = project.clone();
    p.add_part(PlacedPart::new(
        "pot1",
        "potentiometer",
        Hole::strip('b', 10),
        Rotation::R0,
    ));
    for (pin, col) in [("GND", 10), ("A0", 11), ("5V", 12)] {
        p.add_wire(Node::BoardPin(pin.into()), hole('a', col))
            .map_err(|e| e.to_string())?;
    }
    p.to_circuit_spec(lib).map_err(|e| e.to_string())?;
    *project = p;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn root() -> PathBuf {
        PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/.."))
    }

    #[test]
    fn examples_per_board() {
        let uno = examples(&root(), "uno");
        let names: Vec<&str> = uno.iter().map(|e| e.0.as_str()).collect();
        assert_eq!(
            names,
            [
                "adc_read",
                "blink",
                "blink_classic",
                "millis_pwm",
                "serial_echo",
                "serial_hello"
            ]
        );
        assert!(uno
            .iter()
            .all(|e| e.1.to_string_lossy().ends_with("_uno.hex")));
        let mega = examples(&root(), "mega2560");
        assert_eq!(mega.len(), 6);
        assert!(mega
            .iter()
            .all(|e| e.1.to_string_lossy().ends_with("_mega2560.hex")));
        assert!(examples(&root(), "nope").is_empty());
        assert!(examples(Path::new("/nonexistent"), "uno").is_empty());
        assert!(blink_hex(&root(), "uno").exists());
    }
}
