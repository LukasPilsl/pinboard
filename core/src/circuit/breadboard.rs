//! Solderless breadboard model: terminal strips, power rails, centre gap.
//!
//! Orientation: numbered rows run along x, letters and rails along y.
//! Top to bottom: top rails (Plus, Minus), gap, strip a-e, centre gap,
//! strip f-j, gap, bottom rails (Minus, Plus).
//! Strip connectivity: holes a-e of one row are connected, f-j of one row are
//! connected; e and f are NOT connected (centre gap).
//! Rails: each rail is continuous, or split in two halves when `rails_split`
//! is set (first half = indices below ceil(len/2)).
use super::grid::{GridPos, PITCH_MM};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum RailSide {
    Top,
    Bottom,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Polarity {
    Plus,
    Minus,
}

/// A hole. Rows are 1-based; `col` is 'a'..='j' (lowercase); rail `index` is
/// 0-based along the rail.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Hole {
    Strip {
        col: char,
        row: u32,
    },
    Rail {
        side: RailSide,
        polarity: Polarity,
        index: u32,
    },
}

impl Hole {
    pub fn strip(col: char, row: u32) -> Hole {
        Hole::Strip { col, row }
    }
    pub fn rail(side: RailSide, polarity: Polarity, index: u32) -> Hole {
        Hole::Rail {
            side,
            polarity,
            index,
        }
    }
}

/// Electrical group of a hole: holes with equal keys are connected.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum GroupKey {
    /// `upper` is true for f-j.
    Strip { upper: bool, row: u32 },
    Rail {
        side: RailSide,
        polarity: Polarity,
        segment: u8,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Breadboard {
    pub name: String,
    pub rows: u32,
    /// Holes per rail.
    pub rail_len: u32,
    pub rails_split: bool,
}

impl Breadboard {
    /// 830 points: 63 rows * 10 + 4 rails * 50. Rails continuous.
    pub fn full() -> Self {
        Breadboard {
            name: "full-830".into(),
            rows: 63,
            rail_len: 50,
            rails_split: false,
        }
    }
    /// 400 points: 30 rows * 10 + 4 rails * 25. Rails continuous.
    pub fn half() -> Self {
        Breadboard {
            name: "half-400".into(),
            rows: 30,
            rail_len: 25,
            rails_split: false,
        }
    }
    /// Same as [`full`](Self::full) with every rail split in the middle.
    pub fn full_split() -> Self {
        Breadboard {
            name: "full-830-split".into(),
            rails_split: true,
            ..Self::full()
        }
    }
    /// 170 tie points: 17 rows * 10, no power rails (the common mini breadboard).
    pub fn mini() -> Self {
        Breadboard {
            name: "mini-170".into(),
            rows: 17,
            rail_len: 0,
            rails_split: false,
        }
    }
    pub fn custom(name: &str, rows: u32, rail_len: u32, rails_split: bool) -> Self {
        Breadboard {
            name: name.into(),
            rows,
            rail_len,
            rails_split,
        }
    }

    pub fn hole_count(&self) -> usize {
        self.rows as usize * 10 + 4 * self.rail_len as usize
    }

    pub fn contains(&self, h: Hole) -> bool {
        match h {
            Hole::Strip { col, row } => {
                ('a'..='j').contains(&col) && (1..=self.rows).contains(&row)
            }
            Hole::Rail { index, .. } => index < self.rail_len,
        }
    }

    /// Every hole, in a fixed order.
    pub fn holes(&self) -> Vec<Hole> {
        let mut v = Vec::with_capacity(self.hole_count());
        for row in 1..=self.rows {
            for col in 'a'..='j' {
                v.push(Hole::Strip { col, row });
            }
        }
        for side in [RailSide::Top, RailSide::Bottom] {
            for polarity in [Polarity::Plus, Polarity::Minus] {
                for index in 0..self.rail_len {
                    v.push(Hole::Rail {
                        side,
                        polarity,
                        index,
                    });
                }
            }
        }
        v
    }

    /// Connectivity group of a hole, `None` if the hole does not exist.
    pub fn group(&self, h: Hole) -> Option<GroupKey> {
        if !self.contains(h) {
            return None;
        }
        Some(match h {
            Hole::Strip { col, row } => GroupKey::Strip {
                upper: col >= 'f',
                row,
            },
            Hole::Rail {
                side,
                polarity,
                index,
            } => GroupKey::Rail {
                side,
                polarity,
                segment: u8::from(self.rails_split && index >= self.rail_len.div_ceil(2)),
            },
        })
    }

    /// Size in grid cells (width, height).
    pub fn size_cells(&self) -> (u32, u32) {
        (
            self.rows.max(self.rail_len) + 1,
            if self.rail_len == 0 { 15 } else { 18 },
        )
    }

    /// Size in cells after `quarter_turns` clockwise quarter turns (odd turns swap w and h).
    pub fn size_cells_rot(&self, quarter_turns: u8) -> (u32, u32) {
        let (w, h) = self.size_cells();
        if quarter_turns % 4 % 2 == 1 {
            (h, w)
        } else {
            (w, h)
        }
    }

    /// Hole cell after rotating the breadboard `quarter_turns` clockwise inside its own
    /// bounding box (cell indices; the box grows to `size_cells_rot`).
    pub fn hole_cell_rot(&self, h: Hole, quarter_turns: u8) -> Option<(u32, u32)> {
        let (x, y) = self.hole_cell(h)?;
        let (w, ht) = self.size_cells();
        Some(match quarter_turns % 4 {
            0 => (x, y),
            1 => (ht.saturating_sub(1).saturating_sub(y), x),
            2 => (
                w.saturating_sub(1).saturating_sub(x),
                ht.saturating_sub(1).saturating_sub(y),
            ),
            _ => (y, w.saturating_sub(1).saturating_sub(x)),
        })
    }

    /// Hole position in mm on the workspace for a breadboard placed at `origin` (cells) and
    /// rotated by `quarter_turns` clockwise. `None` if the hole does not exist.
    pub fn hole_mm_at(&self, origin: GridPos, quarter_turns: u8, h: Hole) -> Option<(f64, f64)> {
        let (x, y) = self.hole_cell_rot(h, quarter_turns)?;
        Some((
            (origin.x as f64 + x as f64) * PITCH_MM,
            (origin.y as f64 + y as f64) * PITCH_MM,
        ))
    }

    /// Hole position in cells relative to the breadboard origin.
    pub fn hole_cell(&self, h: Hole) -> Option<(u32, u32)> {
        if !self.contains(h) {
            return None;
        }
        Some(match h {
            Hole::Strip { col, row } => (
                row,
                3 + (col as u32 - 'a' as u32) + 2 * u32::from(col >= 'f'),
            ),
            Hole::Rail {
                side,
                polarity,
                index,
            } => {
                let off = self.rows.saturating_sub(self.rail_len) / 2;
                let y = match (side, polarity) {
                    (RailSide::Top, Polarity::Plus) => 0,
                    (RailSide::Top, Polarity::Minus) => 1,
                    (RailSide::Bottom, Polarity::Minus) => 16,
                    (RailSide::Bottom, Polarity::Plus) => 17,
                };
                (off + index + 1, y)
            }
        })
    }

    /// Hole position in mm relative to the breadboard origin.
    pub fn hole_mm(&self, h: Hole) -> Option<(f64, f64)> {
        self.hole_cell(h)
            .map(|(x, y)| (x as f64 * PITCH_MM, y as f64 * PITCH_MM))
    }
}

/// Identity of a breadboard in a circuit. Stable across moves and removals of other
/// breadboards. Wire/leg nodes carry the raw value (`Node::Hole { breadboard: id.0 as usize }`).
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default, Serialize, Deserialize,
)]
#[serde(transparent)]
pub struct BreadboardId(pub u32);

impl BreadboardId {
    /// Value used in `Node::Hole::breadboard`.
    pub fn index(self) -> usize {
        self.0 as usize
    }
}

/// Catalogue of breadboard sizes. Old names (`Full`, `Half`, `FullSplit`) keep their
/// serialized form.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum BreadboardPreset {
    /// 830 points.
    #[default]
    Full,
    /// 400 points.
    Half,
    /// 830 points, rails split in the middle.
    FullSplit,
    /// 170 points, no rails.
    Mini,
    Custom {
        name: String,
        rows: u32,
        rail_len: u32,
        rails_split: bool,
    },
}

impl BreadboardPreset {
    /// Presets for a palette (excludes `Custom`).
    pub fn all() -> [BreadboardPreset; 4] {
        [Self::Full, Self::Half, Self::FullSplit, Self::Mini]
    }

    pub fn display_name(&self) -> String {
        match self {
            Self::Full => "Breadboard 830".into(),
            Self::Half => "Breadboard 400".into(),
            Self::FullSplit => "Breadboard 830 (split rails)".into(),
            Self::Mini => "Breadboard 170".into(),
            Self::Custom { name, .. } => name.clone(),
        }
    }

    pub fn build(&self) -> Breadboard {
        match self {
            Self::Full => Breadboard::full(),
            Self::Half => Breadboard::half(),
            Self::FullSplit => Breadboard::full_split(),
            Self::Mini => Breadboard::mini(),
            Self::Custom {
                name,
                rows,
                rail_len,
                rails_split,
            } => Breadboard::custom(name, *rows, *rail_len, *rails_split),
        }
    }
}

impl From<&Breadboard> for BreadboardPreset {
    fn from(b: &Breadboard) -> Self {
        for p in BreadboardPreset::all() {
            if p.build() == *b {
                return p;
            }
        }
        BreadboardPreset::Custom {
            name: b.name.clone(),
            rows: b.rows,
            rail_len: b.rail_len,
            rails_split: b.rails_split,
        }
    }
}

/// One placed breadboard: what a circuit and a project store.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BreadboardSpec {
    pub id: BreadboardId,
    pub preset: BreadboardPreset,
    #[serde(default)]
    pub origin_cell: GridPos,
    /// Clockwise quarter turns; values are taken modulo 4.
    #[serde(default)]
    pub rotation: u8,
}

impl BreadboardSpec {
    pub fn new(id: u32, preset: BreadboardPreset) -> Self {
        BreadboardSpec {
            id: BreadboardId(id),
            preset,
            origin_cell: GridPos::default(),
            rotation: 0,
        }
    }
    pub fn at(mut self, origin: GridPos, rotation: u8) -> Self {
        self.origin_cell = origin;
        self.rotation = rotation % 4;
        self
    }
    pub fn from_breadboard(id: u32, bb: &Breadboard) -> Self {
        Self::new(id, BreadboardPreset::from(bb))
    }
    pub fn build(&self) -> Breadboard {
        self.preset.build()
    }
    /// Size in cells including rotation.
    pub fn size_cells(&self) -> (u32, u32) {
        self.build().size_cells_rot(self.rotation)
    }
    pub fn hole_mm(&self, h: Hole) -> Option<(f64, f64)> {
        self.build().hole_mm_at(self.origin_cell, self.rotation, h)
    }
}

/// Either the current spec or the pre-multi-breadboard bare `Breadboard`.
#[derive(Deserialize)]
#[serde(untagged)]
enum BbEntry {
    New(BreadboardSpec),
    Old(Breadboard),
}

/// Deserialize a list of breadboards, accepting old bare `Breadboard` entries: they become
/// specs with id = list index, origin (0,0), no rotation (old holes addressed breadboards by index).
pub fn de_breadboards<'de, D: serde::Deserializer<'de>>(
    d: D,
) -> Result<Vec<BreadboardSpec>, D::Error> {
    let v = Vec::<BbEntry>::deserialize(d)?;
    Ok(v.into_iter()
        .enumerate()
        .map(|(i, e)| match e {
            BbEntry::New(s) => s,
            BbEntry::Old(b) => BreadboardSpec::from_breadboard(i as u32, &b),
        })
        .collect())
}
