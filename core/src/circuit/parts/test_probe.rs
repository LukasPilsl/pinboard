//! Unit-test-only part proving that a new file in this folder is registered with no other edit
//! (`core/build.rs` compiles `test_*.rs` under `cfg(test)` only).
use crate::circuit::component::Component;
use crate::circuit::part::{self, Inputs, PartModel, PartType};
use crate::circuit::solver::{Element, SolverOptions};

pub static PART: PartType = PartType {
    type_name: "test_probe",
    parse,
};

struct Probe;

fn parse(t: &toml::Table, c: &Component) -> Result<Box<dyn PartModel>, String> {
    if let Some(k) = t.keys().next() {
        return Err(format!("unknown field `{k}`"));
    }
    part::require_pin_count(c, "test_probe", 1)?;
    Ok(Box::new(Probe))
}

impl PartModel for Probe {
    fn stamp(&self, _: &[usize], _: &Inputs, _: &SolverOptions, _: &mut Vec<Element>) {}
}

#[test]
fn dropped_in_file_is_auto_registered() {
    assert!(part::find("test_probe").is_some());
    let toml = "[component]\nname='p'\ndisplay_name='P'\ncategory='c'\nversion='1'\n\
                [[pins]]\nname='a'\nx_mm=0.0\ny_mm=0.0\n\
                [footprint]\nwidth_mm=2.54\nheight_mm=2.54\n\
                [behavior]\ntype='test_probe'\n";
    assert!(Component::from_toml_str(toml).is_ok());
    let bad = toml.replace("type='test_probe'", "type='test_probe'\nbogus=1");
    assert!(Component::from_toml_str(&bad)
        .unwrap_err()
        .contains("unknown field"));
}
