//! Circuit commands: breadboard layouts, the component library, placement checks and the circuit
//! check. All geometry comes from `pinboard-core` / `pinboard-engine`; the UI never re-derives the
//! breadboard model (browser mode reads the generated fixture `desktop/ui/src/lib/circuit/layouts.json`).
//!
//! Hole ids: strip holes are `<col><row>` (`a5`, `j63`); rail holes are `<T|B><+|-><index>`
//! (`T+0`, `B-49`, 0-based along the rail).

use pinboard_core::board::Board;
use pinboard_core::circuit::breadboard::{
    Breadboard, BreadboardPreset, BreadboardSpec, GroupKey, Hole, Polarity, RailSide,
};
use pinboard_core::circuit::component::{Component, ComponentPin, Footprint, Mount};
use pinboard_core::circuit::component_loader::ComponentLibrary;
use pinboard_core::circuit::grid::GridPos;
use pinboard_core::circuit::Wire;
use pinboard_core::circuit::{Circuit, CircuitSpec, PlacedComponent};
use pinboard_engine::placement::{self, Occupancy};
use pinboard_engine::project::Rotation;
use serde::{Deserialize, Serialize};

// ---------------------------------------------------------------- ids

pub fn hole_id(h: Hole) -> String {
    match h {
        Hole::Strip { col, row } => format!("{col}{row}"),
        Hole::Rail {
            side,
            polarity,
            index,
        } => format!(
            "{}{}{index}",
            if side == RailSide::Top { 'T' } else { 'B' },
            if polarity == Polarity::Plus { '+' } else { '-' }
        ),
    }
}

pub fn parse_hole(s: &str) -> Result<Hole, String> {
    let bad = || format!("bad hole id '{s}'");
    let mut ch = s.chars();
    let c = ch.next().ok_or_else(bad)?;
    let rest: String = ch.collect();
    if c == 'T' || c == 'B' {
        let pol = match rest.chars().next() {
            Some('+') => Polarity::Plus,
            Some('-') => Polarity::Minus,
            _ => return Err(bad()),
        };
        let index = rest[1..].parse().map_err(|_| bad())?;
        let side = if c == 'T' {
            RailSide::Top
        } else {
            RailSide::Bottom
        };
        Ok(Hole::rail(side, pol, index))
    } else if ('a'..='j').contains(&c) {
        Ok(Hole::strip(c, rest.parse().map_err(|_| bad())?))
    } else {
        Err(bad())
    }
}

fn preset_from_id(id: &str) -> Result<BreadboardPreset, String> {
    Ok(match id {
        "full" => BreadboardPreset::Full,
        "half" => BreadboardPreset::Half,
        "full_split" => BreadboardPreset::FullSplit,
        "mini" => BreadboardPreset::Mini,
        _ => return Err(format!("unknown breadboard preset '{id}'")),
    })
}

fn preset_id(p: &BreadboardPreset) -> &'static str {
    match p {
        BreadboardPreset::Full => "full",
        BreadboardPreset::Half => "half",
        BreadboardPreset::FullSplit => "full_split",
        BreadboardPreset::Mini => "mini",
        BreadboardPreset::Custom { .. } => "custom",
    }
}

fn rotation(q: u8) -> Rotation {
    match q % 4 {
        0 => Rotation::R0,
        1 => Rotation::R90,
        2 => Rotation::R180,
        _ => Rotation::R270,
    }
}

/// Net key of a hole: holes with the same key are connected.
fn net_key(bb: &Breadboard, h: Hole) -> String {
    match bb.group(h) {
        Some(GroupKey::Strip { upper, row }) => format!("s{row}{}", if upper { 'u' } else { 'l' }),
        Some(GroupKey::Rail {
            side,
            polarity,
            segment,
        }) => format!(
            "r{}{}{segment}",
            if side == RailSide::Top { 'T' } else { 'B' },
            if polarity == Polarity::Plus { '+' } else { '-' }
        ),
        None => String::new(),
    }
}

// ---------------------------------------------------------------- breadboard layout

#[derive(Serialize)]
pub struct PresetInfo {
    pub id: &'static str,
    pub name: String,
    pub points: usize,
}

#[derive(Serialize)]
pub struct LayoutHole {
    pub id: String,
    /// Cell position relative to the breadboard origin (unrotated); mm = cell * 2.54.
    pub x: u32,
    pub y: u32,
    pub net: String,
}

#[derive(Serialize)]
pub struct Layout {
    pub preset: String,
    pub name: String,
    pub rows: u32,
    pub rail_len: u32,
    pub rails_split: bool,
    /// Size in cells (unrotated).
    pub w: u32,
    pub h: u32,
    pub pitch_mm: f64,
    pub holes: Vec<LayoutHole>,
}

pub fn layout_of(preset: &str) -> Result<Layout, String> {
    let p = preset_from_id(preset)?;
    let bb = p.build();
    let (w, h) = bb.size_cells();
    let holes = bb
        .holes()
        .into_iter()
        .map(|hole| {
            let (x, y) = bb.hole_cell(hole).expect("hole of this breadboard");
            LayoutHole {
                id: hole_id(hole),
                x,
                y,
                net: net_key(&bb, hole),
            }
        })
        .collect();
    Ok(Layout {
        preset: preset.into(),
        name: p.display_name(),
        rows: bb.rows,
        rail_len: bb.rail_len,
        rails_split: bb.rails_split,
        w,
        h,
        pitch_mm: pinboard_core::circuit::PITCH_MM,
        holes,
    })
}

pub fn presets() -> Vec<PresetInfo> {
    BreadboardPreset::all()
        .iter()
        .map(|p| PresetInfo {
            id: preset_id(p),
            name: p.display_name(),
            points: p.build().hole_count(),
        })
        .collect()
}

#[tauri::command]
pub fn breadboard_presets() -> Vec<PresetInfo> {
    presets()
}

#[tauri::command]
pub fn breadboard_layout(preset: String) -> Result<Layout, String> {
    layout_of(&preset)
}

// ---------------------------------------------------------------- component library

// `COMPONENT_TOMLS`: every `components/*/component.toml`, generated by `build.rs`.
include!(concat!(env!("OUT_DIR"), "/components_gen.rs"));

fn library() -> ComponentLibrary {
    let mut lib = ComponentLibrary::default();
    for src in COMPONENT_TOMLS.iter().copied() {
        let c = Component::from_toml_str(src).expect("bundled component.toml is valid");
        lib.insert(c);
    }
    lib
}

#[derive(Serialize)]
pub struct ComponentInfo {
    pub name: String,
    pub display_name: String,
    pub category: String,
    pub description: String,
    /// Optional palette hiding (`hidden = true` in `[component]`).
    pub hidden: bool,
    /// Mount mode (`[component] mount`): `breadboard`, `free` or `any`.
    pub mount: Mount,
    pub pins: Vec<ComponentPin>,
    pub footprint: Footprint,
    /// Default props: the `[behavior]` table (`type`, `resistance_ohm`, `color`, ...).
    pub behavior: serde_json::Value,
}

#[tauri::command]
pub fn component_library() -> Vec<ComponentInfo> {
    let lib = library();
    lib.names()
        .filter_map(|n| lib.get(n))
        .map(|c| ComponentInfo {
            name: c.name().to_string(),
            display_name: c.component.display_name.clone(),
            category: c.component.category.clone(),
            description: c.component.description.clone(),
            hidden: c.component.hidden,
            mount: c.component.mount,
            pins: c.pins.clone(),
            footprint: c.footprint.clone(),
            behavior: serde_json::to_value(&c.behavior).unwrap_or_default(),
        })
        .collect()
}

// ---------------------------------------------------------------- diagnostics

#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct Diagnostic {
    /// "error" or "warning".
    pub severity: &'static str,
    pub part: Option<String>,
    pub breadboard: Option<u32>,
    pub message: String,
    /// Hole ids to highlight (the shared strip).
    pub holes: Vec<String>,
}

fn strip_name(h: Hole) -> String {
    match h {
        Hole::Strip { col, row } => format!("row {row} {}", if col >= 'f' { "f-j" } else { "a-e" }),
        Hole::Rail { side, polarity, .. } => format!(
            "{} {} rail",
            if side == RailSide::Top {
                "top"
            } else {
                "bottom"
            },
            if polarity == Polarity::Plus { "+" } else { "-" }
        ),
    }
}

/// Every hole sharing a strip with `h`.
fn strip_holes(bb: &Breadboard, h: Hole) -> Vec<String> {
    let g = bb.group(h);
    bb.holes()
        .into_iter()
        .filter(|x| bb.group(*x) == g)
        .map(hole_id)
        .collect()
}

/// Diagnostic for 2-leg parts whose legs share a strip (`LED legs share a strip`).
fn shared_strip(
    bb: &Breadboard,
    bb_id: Option<u32>,
    id: Option<&str>,
    def: &Component,
    holes: &[Hole],
    severity: &'static str,
) -> Option<Diagnostic> {
    if holes.len() != 2 || holes[0] == holes[1] || bb.group(holes[0]) != bb.group(holes[1]) {
        return None;
    }
    let name = &def.component.display_name;
    let at = strip_name(holes[0]);
    let message = match id {
        Some(id) => format!(
            "{id}: {name} legs share a strip ({at}). The part is shorted out; move one leg to another row."
        ),
        None => format!("{name} legs share a strip ({at}); the part would be shorted out."),
    };
    Some(Diagnostic {
        severity,
        part: id.map(str::to_string),
        breadboard: bb_id,
        message,
        holes: strip_holes(bb, holes[0]),
    })
}

// ---------------------------------------------------------------- placement_check

#[derive(Deserialize)]
pub struct PlacementReq {
    pub preset: String,
    pub component: String,
    /// Hole under pin 0.
    pub anchor: String,
    pub rotation: u8,
    /// Hole ids on this breadboard used by other parts.
    #[serde(default)]
    pub occupied: Vec<String>,
}

#[derive(Serialize)]
pub struct PlacementResult {
    pub ok: bool,
    /// Leg holes (empty if a leg is off the board).
    pub holes: Vec<String>,
    pub error: Option<String>,
    pub warnings: Vec<Diagnostic>,
}

pub fn placement_check_impl(req: &PlacementReq) -> Result<PlacementResult, String> {
    let bb = preset_from_id(&req.preset)?.build();
    let lib = library();
    let def = lib
        .get(&req.component)
        .ok_or_else(|| format!("unknown component '{}'", req.component))?;
    let anchor = parse_hole(&req.anchor)?;
    let mut occ = Occupancy::new();
    for o in &req.occupied {
        occ.insert((0, parse_hole(o)?), "another part".into());
    }
    let c = placement::check(0, &bb, def, anchor, rotation(req.rotation), &occ, None);
    let warnings = shared_strip(&bb, None, None, def, &c.holes, "warning")
        .into_iter()
        .collect();
    Ok(PlacementResult {
        ok: c.ok(),
        holes: c.holes.iter().map(|h| hole_id(*h)).collect(),
        error: c.error.map(|e| e.to_string()),
        warnings,
    })
}

#[tauri::command]
pub fn placement_check(req: PlacementReq) -> Result<PlacementResult, String> {
    placement_check_impl(&req)
}

// ---------------------------------------------------------------- circuit_check

#[derive(Deserialize)]
pub struct BbIn {
    pub id: u32,
    pub preset: String,
    pub x: i32,
    pub y: i32,
    #[serde(default)]
    pub rotation: u8,
}

#[derive(Deserialize)]
pub struct PartIn {
    pub id: String,
    pub component: String,
    /// Breadboard and hole of pin 0; absent for a free-standing part (`ground` set instead).
    #[serde(default)]
    pub bb: u32,
    #[serde(default)]
    pub hole: String,
    #[serde(default)]
    pub rotation: u8,
    /// Free-standing on the canvas ground: no holes, pins are standalone nodes.
    #[serde(default)]
    pub ground: bool,
}

#[derive(Deserialize)]
pub struct CircuitIn {
    pub board: String,
    #[serde(default)]
    pub breadboards: Vec<BbIn>,
    #[serde(default)]
    pub parts: Vec<PartIn>,
    /// Wires as core `Wire` JSON (`{"a": {"BoardPin": "D13"}, "b": {"Hole": {...}}}`).
    #[serde(default)]
    pub wires: Vec<Wire>,
}

#[derive(Serialize)]
pub struct CheckResult {
    pub ok: bool,
    pub diagnostics: Vec<Diagnostic>,
}

const UNO_TOML: &str = include_str!("../../../boards/uno/board.toml");
const MEGA_TOML: &str = include_str!("../../../boards/mega2560/board.toml");

pub fn circuit_check_impl(spec: &CircuitIn) -> Result<CheckResult, String> {
    let board = Board::from_toml_str(match spec.board.as_str() {
        "uno" => UNO_TOML,
        "mega2560" => MEGA_TOML,
        b => return Err(format!("unknown board '{b}'")),
    })
    .map_err(|e| e.to_string())?;
    let lib = library();
    let mut specs = Vec::new();
    for b in &spec.breadboards {
        specs.push(
            BreadboardSpec::new(b.id, preset_from_id(&b.preset)?)
                .at(GridPos::new(b.x, b.y), b.rotation),
        );
    }
    let mut diags = Vec::new();
    let mut components = Vec::new();
    for p in &spec.parts {
        if p.ground {
            if lib.get(&p.component).is_none() {
                return Err(format!("unknown component '{}'", p.component));
            }
            components.push(PlacedComponent {
                id: p.id.clone(),
                component: p.component.clone(),
                holes: Vec::new(),
            });
            continue;
        }
        let bs = specs
            .iter()
            .find(|b| b.id.0 == p.bb)
            .ok_or_else(|| format!("{}: unknown breadboard {}", p.id, p.bb))?;
        let def = lib
            .get(&p.component)
            .ok_or_else(|| format!("unknown component '{}'", p.component))?;
        let bb = bs.build();
        let anchor = parse_hole(&p.hole)?;
        match placement::leg_holes(&bb, def, anchor, rotation(p.rotation)) {
            Ok(holes) => {
                diags.extend(shared_strip(
                    &bb,
                    Some(p.bb),
                    Some(&p.id),
                    def,
                    &holes,
                    "error",
                ));
                components.push(PlacedComponent {
                    id: p.id.clone(),
                    component: p.component.clone(),
                    holes: holes.into_iter().map(|h| (p.bb as usize, h)).collect(),
                });
            }
            Err(e) => diags.push(Diagnostic {
                severity: "error",
                part: Some(p.id.clone()),
                breadboard: Some(p.bb),
                message: format!("{}: {e}", p.id),
                holes: vec![],
            }),
        }
    }
    let circuit = CircuitSpec {
        breadboards: specs,
        wires: spec.wires.clone(),
        components,
    };
    if let Err(e) = Circuit::build(&board, &lib, &circuit) {
        diags.push(Diagnostic {
            severity: "error",
            part: None,
            breadboard: None,
            message: e.to_string(),
            holes: vec![],
        });
    }
    Ok(CheckResult {
        ok: diags.iter().all(|d| d.severity != "error"),
        diagnostics: diags,
    })
}

#[tauri::command]
pub fn circuit_check(spec: CircuitIn) -> Result<CheckResult, String> {
    circuit_check_impl(&spec)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn part(id: &str, c: &str, hole: &str, rot: u8) -> PartIn {
        PartIn {
            id: id.into(),
            component: c.into(),
            bb: 0,
            hole: hole.into(),
            rotation: rot,
            ground: false,
        }
    }
    fn spec(parts: Vec<PartIn>) -> CircuitIn {
        CircuitIn {
            board: "uno".into(),
            breadboards: vec![BbIn {
                id: 0,
                preset: "full".into(),
                x: 30,
                y: 0,
                rotation: 0,
            }],
            parts,
            wires: vec![],
        }
    }

    #[test]
    fn hole_ids_round_trip() {
        for p in BreadboardPreset::all() {
            let bb = p.build();
            for h in bb.holes() {
                assert_eq!(parse_hole(&hole_id(h)).unwrap(), h);
            }
        }
        assert!(parse_hole("z9").is_err());
    }

    #[test]
    fn layouts_have_all_holes_and_nets() {
        let l = layout_of("full").unwrap();
        assert_eq!(l.holes.len(), 830);
        assert_eq!((l.w, l.h), (64, 18));
        let net = |id: &str| l.holes.iter().find(|h| h.id == id).unwrap().net.clone();
        assert_eq!(net("a5"), net("e5"));
        assert_ne!(net("e5"), net("f5"));
        assert_eq!(net("T+0"), net("T+49"));
        let s = layout_of("full_split").unwrap();
        let net = |id: &str| s.holes.iter().find(|h| h.id == id).unwrap().net.clone();
        assert_ne!(net("T+0"), net("T+49"));
        assert_eq!(layout_of("mini").unwrap().holes.len(), 170);
        assert_eq!(layout_of("half").unwrap().holes.len(), 400);
        assert!(layout_of("nope").is_err());
    }

    /// The browser fixture is generated from core; keep it current.
    /// Regenerate: `UPDATE_FIXTURES=1 cargo test -p pinboard-desktop fixture`.
    #[test]
    fn fixture_matches_core() {
        let all: Vec<_> = presets()
            .iter()
            .map(|p| serde_json::to_value(layout_of(p.id).unwrap()).unwrap())
            .collect();
        let json = serde_json::json!({ "presets": presets(), "layouts": all });
        let text = serde_json::to_string(&json).unwrap() + "\n";
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../ui/src/lib/circuit/layouts.json"
        );
        if std::env::var("UPDATE_FIXTURES").is_ok() {
            std::fs::write(path, &text).unwrap();
        }
        assert!(
            std::fs::read_to_string(path).unwrap_or_default() == text,
            "layouts.json is stale: UPDATE_FIXTURES=1 cargo test -p pinboard-desktop fixture"
        );
    }

    #[test]
    fn library_lists_components_and_matches_folder() {
        let infos = component_library();
        let names: Vec<_> = infos.iter().map(|c| c.name.as_str()).collect();
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../components");
        let scanned = ComponentLibrary::scan(dir).unwrap();
        let folder: Vec<&str> = scanned.names().collect();
        assert_eq!(names, folder);
        let led = infos.iter().find(|c| c.name == "led").unwrap();
        assert_eq!(led.pins.len(), 2);
        assert_eq!(led.behavior["type"], "led");
        assert_eq!(led.behavior["color"], "red");
    }

    #[test]
    fn placement_warns_when_legs_share_a_strip() {
        let req = |rot| PlacementReq {
            preset: "full".into(),
            component: "led".into(),
            anchor: "b3".into(),
            rotation: rot,
            occupied: vec![],
        };
        let ok = placement_check_impl(&req(0)).unwrap();
        assert!(ok.ok && ok.warnings.is_empty());
        let w = placement_check_impl(&req(1)).unwrap();
        assert!(w.ok);
        assert_eq!(w.holes, ["b3", "c3"]);
        assert!(w.warnings[0].message.contains("LED legs share a strip"));
        assert_eq!(w.warnings[0].holes, ["a3", "b3", "c3", "d3", "e3"]);
        let mut busy = req(0);
        busy.occupied = vec!["b4".into()];
        assert!(!placement_check_impl(&busy).unwrap().ok);
    }

    #[test]
    fn circuit_check_names_part_and_strip_for_shorted_led() {
        let r = circuit_check_impl(&spec(vec![part("led1", "led", "b3", 1)])).unwrap();
        assert!(!r.ok);
        let d = &r.diagnostics[0];
        assert_eq!(d.part.as_deref(), Some("led1"));
        assert!(
            d.message.contains("LED legs share a strip"),
            "{}",
            d.message
        );
        assert!(d.message.contains("led1"));
        assert_eq!(d.holes.len(), 5);
    }

    #[test]
    fn library_reports_mount_modes() {
        let infos = component_library();
        let mount = |n: &str| infos.iter().find(|c| c.name == n).unwrap().mount;
        assert_eq!(mount("led"), Mount::Breadboard);
        assert_eq!(mount("battery-9v"), Mount::Free);
        assert_eq!(mount("power-supply"), Mount::Free);
        assert_eq!(mount("servo"), Mount::Any);
        let json = serde_json::to_value(&infos[0]).unwrap();
        assert!(json["mount"].is_string());
    }

    #[test]
    fn circuit_check_accepts_ground_parts_with_wires() {
        let mut s = spec(vec![part("led1", "led", "b3", 0)]);
        s.parts.push(PartIn {
            id: "battery-9v1".into(),
            component: "battery-9v".into(),
            bb: 0,
            hole: String::new(),
            rotation: 0,
            ground: true,
        });
        let w: Wire = serde_json::from_value(serde_json::json!({
            "a": {"Pin": {"component": "battery-9v1", "pin": "plus"}},
            "b": {"Hole": {"breadboard": 0, "hole": {"Strip": {"col": "a", "row": 3}}}}
        }))
        .unwrap();
        s.wires = vec![w];
        let r = circuit_check_impl(&s).unwrap();
        assert!(r.ok, "{:?}", r.diagnostics);
        s.parts[1].component = "nope".into();
        assert!(circuit_check_impl(&s).is_err());
    }

    #[test]
    fn circuit_check_ok_for_good_parts() {
        let r = circuit_check_impl(&spec(vec![
            part("led1", "led", "b3", 0),
            part("resistor1", "resistor", "c10", 0),
        ]))
        .unwrap();
        assert!(r.ok, "{:?}", r.diagnostics);
        let bad = CircuitIn {
            board: "x".into(),
            breadboards: vec![],
            parts: vec![],
            wires: vec![],
        };
        assert!(circuit_check_impl(&bad).is_err());
    }

    #[test]
    fn circuit_check_accepts_wires_from_any_header_pin() {
        let mut s = spec(vec![part("led1", "led", "b3", 0)]);
        let wire = |pin: &str, row: u32| -> Wire {
            serde_json::from_value(serde_json::json!({
                "a": {"BoardPin": pin},
                "b": {"Hole": {"breadboard": 0, "hole": {"Strip": {"col": "a", "row": row}}}}
            }))
            .unwrap()
        };
        s.wires = vec![wire("D13", 3), wire("GND", 12), wire("5V", 20)];
        let r = circuit_check_impl(&s).unwrap();
        assert!(r.ok, "{:?}", r.diagnostics);
        // GND and 5V on one strip is a short.
        s.wires = vec![wire("GND", 12), wire("5V", 12)];
        assert!(!circuit_check_impl(&s).unwrap().ok);
        // An unknown header pin is reported as an error, not silently dropped.
        s.wires = vec![wire("D99", 3)];
        assert!(!circuit_check_impl(&s).unwrap().ok);
    }
}
