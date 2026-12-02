//! Part models, one file per type. `core/build.rs` registers every `<type>.rs` in this folder
//! (see `docs/component-catalog.md`); nothing here needs editing to add a part.
include!(concat!(env!("OUT_DIR"), "/parts_gen.rs"));
