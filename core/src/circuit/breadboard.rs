//! Solderless breadboard model: terminal strips, power rails, centre gap.
//!
//! Orientation: numbered rows run along x, letters and rails along y.
//! Top to bottom: top rails (Plus, Minus), gap, strip a-e, centre gap,
//! strip f-j, gap, bottom rails (Minus, Plus).
//! Strip connectivity: holes a-e of one row are connected, f-j of one row are
//! connected; e and f are NOT connected (centre gap).
//! Rails: each rail is continuous, or split in two halves when `rails_split`
//! is set (first half = indices below ceil(len/2)).
use super::grid::PITCH_MM;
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
        (self.rows.max(self.rail_len) + 1, 18)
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
