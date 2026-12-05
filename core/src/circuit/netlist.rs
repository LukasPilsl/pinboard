//! Net calculation with union-find over holes, board pins and component pins.
use super::breadboard::{de_breadboards, Breadboard, BreadboardSpec, GroupKey, Hole};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// A component pin: component instance id plus pin name.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct PinRef {
    pub component: String,
    pub pin: String,
}

impl PinRef {
    pub fn new(component: &str, pin: &str) -> Self {
        PinRef {
            component: component.into(),
            pin: pin.into(),
        }
    }
}

/// Minimal view of a component for netlisting.
pub trait Pinned {
    fn pins(&self) -> &[PinRef];
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Node {
    Hole { breadboard: usize, hole: Hole },
    BoardPin(String),
    Pin(PinRef),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Wire {
    pub a: Node,
    pub b: Node,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Leg {
    pub pin: PinRef,
    pub breadboard: usize,
    pub hole: Hole,
}

/// Plain, saveable description of a circuit.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct NetlistSpec {
    /// Old files with bare `Breadboard` entries still load (id = list index).
    #[serde(deserialize_with = "de_breadboards")]
    pub breadboards: Vec<BreadboardSpec>,
    pub board_pins: Vec<String>,
    pub wires: Vec<Wire>,
    pub legs: Vec<Leg>,
    /// Pins of free-standing parts (no breadboard leg): standalone nodes joined to the rest only
    /// by wires. Absent in files without such parts.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub free_pins: Vec<PinRef>,
}

impl NetlistSpec {
    pub fn build(&self) -> Result<Netlist, NetlistError> {
        let mut n = Netlist::new();
        for b in &self.breadboards {
            n.add_breadboard_spec(b.clone())?;
        }
        for p in &self.board_pins {
            n.add_board_pin(p);
        }
        for w in &self.wires {
            n.add_wire(w.a.clone(), w.b.clone())?;
        }
        for l in &self.legs {
            n.insert_leg(l.pin.clone(), l.breadboard, l.hole)?;
        }
        for p in &self.free_pins {
            n.add_free_pin(p.clone())?;
        }
        Ok(n)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NetlistError {
    UnknownBreadboard(usize),
    DuplicateBreadboard(usize),
    UnknownHole {
        breadboard: usize,
        hole: Hole,
    },
    UnknownBoardPin(String),
    /// A hole already holds a leg.
    HoleOccupied {
        breadboard: usize,
        hole: Hole,
        by: PinRef,
    },
    PinAlreadyPlaced(PinRef),
    WrongLegCount {
        expected: usize,
        got: usize,
    },
}

impl std::fmt::Display for NetlistError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            NetlistError::UnknownBreadboard(i) => write!(f, "no breadboard {i}"),
            NetlistError::DuplicateBreadboard(i) => write!(f, "duplicate breadboard id {i}"),
            NetlistError::UnknownHole { breadboard, hole } => {
                write!(f, "breadboard {breadboard} has no hole {hole:?}")
            }
            NetlistError::UnknownBoardPin(p) => write!(f, "unknown board pin {p}"),
            NetlistError::HoleOccupied {
                breadboard,
                hole,
                by,
            } => write!(
                f,
                "hole {hole:?} on breadboard {breadboard} already holds {}.{}",
                by.component, by.pin
            ),
            NetlistError::PinAlreadyPlaced(p) => {
                write!(f, "pin {}.{} is already placed", p.component, p.pin)
            }
            NetlistError::WrongLegCount { expected, got } => {
                write!(f, "expected {expected} holes, got {got}")
            }
        }
    }
}
impl std::error::Error for NetlistError {}

/// Stable net id: index into [`Netlist::nets`] (nets are ordered by their
/// smallest member under `Node`'s `Ord`).
pub type NetId = usize;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Net {
    pub id: NetId,
    pub members: Vec<Node>,
}

/// Names recognised as power nets, matched against board pin names.
pub const POWER_NAMES: [&str; 4] = ["GND", "5V", "3V3", "VIN"];

#[derive(Debug, Clone, Default)]
pub struct Netlist {
    spec: NetlistSpec,
    index: HashMap<Node, usize>,
    nodes: Vec<Node>,
    parent: Vec<usize>,
    size: Vec<usize>,
    occupied: HashMap<(usize, Hole), PinRef>,
    /// Breadboard models by id value.
    boards: HashMap<usize, Breadboard>,
    /// Lazily computed node index -> NetId table; reset on every mutation.
    net_ids: std::sync::OnceLock<Vec<NetId>>,
}

impl Netlist {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn spec(&self) -> &NetlistSpec {
        &self.spec
    }

    fn node(&mut self, n: Node) -> usize {
        if let Some(&i) = self.index.get(&n) {
            return i;
        }
        self.net_ids = Default::default();
        let i = self.nodes.len();
        self.nodes.push(n.clone());
        self.index.insert(n, i);
        self.parent.push(i);
        self.size.push(1);
        i
    }

    fn find(&self, mut i: usize) -> usize {
        while self.parent[i] != i {
            i = self.parent[i];
        }
        i
    }

    fn union(&mut self, a: usize, b: usize) {
        let (mut a, mut b) = (self.find(a), self.find(b));
        if a == b {
            return;
        }
        self.net_ids = Default::default();
        if self.size[a] < self.size[b] {
            std::mem::swap(&mut a, &mut b);
        }
        self.parent[b] = a;
        self.size[a] += self.size[b];
    }

    /// Add a breadboard under the next free id (convenience for one-off use). Returns the id.
    pub fn add_breadboard(&mut self, bb: Breadboard) -> usize {
        let id = self
            .spec
            .breadboards
            .iter()
            .map(|b| b.id.index() + 1)
            .max()
            .unwrap_or(0);
        let spec = BreadboardSpec::from_breadboard(id as u32, &bb);
        // The id is fresh, so this cannot fail.
        let _ = self.add_breadboard_spec(spec);
        id
    }

    /// Add a breadboard (all its holes become nodes; strips and rails connect per breadboard).
    /// Ids are unique; strips of different breadboards never share a net.
    pub fn add_breadboard_spec(&mut self, spec: BreadboardSpec) -> Result<usize, NetlistError> {
        let idx = spec.id.index();
        if self.boards.contains_key(&idx) {
            return Err(NetlistError::DuplicateBreadboard(idx));
        }
        let bb = spec.build();
        let mut anchors: HashMap<GroupKey, usize> = HashMap::new();
        for hole in bb.holes() {
            let n = self.node(Node::Hole {
                breadboard: idx,
                hole,
            });
            if let Some(g) = bb.group(hole) {
                match anchors.get(&g) {
                    Some(&a) => self.union(a, n),
                    None => {
                        anchors.insert(g, n);
                    }
                }
            }
        }
        self.boards.insert(idx, bb);
        self.spec.breadboards.push(spec);
        Ok(idx)
    }

    /// Register a board header pin by name. Re-adding a name is a no-op, so
    /// several physical pins with the same name (e.g. GND) share one node.
    pub fn add_board_pin(&mut self, name: &str) {
        if !self.spec.board_pins.iter().any(|p| p == name) {
            self.spec.board_pins.push(name.to_string());
        }
        self.node(Node::BoardPin(name.to_string()));
    }

    fn check_node(&self, n: &Node) -> Result<(), NetlistError> {
        match n {
            Node::Hole { breadboard, hole } => {
                let bb = self
                    .boards
                    .get(breadboard)
                    .ok_or(NetlistError::UnknownBreadboard(*breadboard))?;
                if !bb.contains(*hole) {
                    return Err(NetlistError::UnknownHole {
                        breadboard: *breadboard,
                        hole: *hole,
                    });
                }
                Ok(())
            }
            Node::BoardPin(p) => {
                if self.spec.board_pins.contains(p) {
                    Ok(())
                } else {
                    Err(NetlistError::UnknownBoardPin(p.clone()))
                }
            }
            Node::Pin(_) => Ok(()),
        }
    }

    /// Jumper wire between two nodes (hole/hole or hole/board pin).
    pub fn add_wire(&mut self, a: Node, b: Node) -> Result<(), NetlistError> {
        self.check_node(&a)?;
        self.check_node(&b)?;
        let (ia, ib) = (self.node(a.clone()), self.node(b.clone()));
        self.union(ia, ib);
        self.spec.wires.push(Wire { a, b });
        Ok(())
    }

    /// Insert one component leg into a hole. A hole holds at most one leg and
    /// a pin has one leg.
    pub fn insert_leg(
        &mut self,
        pin: PinRef,
        breadboard: usize,
        hole: Hole,
    ) -> Result<(), NetlistError> {
        let hn = Node::Hole { breadboard, hole };
        self.check_node(&hn)?;
        if let Some(by) = self.occupied.get(&(breadboard, hole)) {
            return Err(NetlistError::HoleOccupied {
                breadboard,
                hole,
                by: by.clone(),
            });
        }
        if self.spec.legs.iter().any(|l| l.pin == pin) {
            return Err(NetlistError::PinAlreadyPlaced(pin));
        }
        let (ih, ip) = (self.node(hn), self.node(Node::Pin(pin.clone())));
        self.union(ih, ip);
        self.occupied.insert((breadboard, hole), pin.clone());
        self.spec.legs.push(Leg {
            pin,
            breadboard,
            hole,
        });
        Ok(())
    }

    /// Register the pin of a free-standing part as a standalone node. A pin has one placement.
    pub fn add_free_pin(&mut self, pin: PinRef) -> Result<(), NetlistError> {
        if self.spec.legs.iter().any(|l| l.pin == pin) || self.spec.free_pins.contains(&pin) {
            return Err(NetlistError::PinAlreadyPlaced(pin));
        }
        self.node(Node::Pin(pin.clone()));
        self.spec.free_pins.push(pin);
        Ok(())
    }

    /// Insert all legs of a component (one hole per pin, in pin order).
    /// Nothing is changed if any leg is rejected.
    pub fn insert_component<P: Pinned>(
        &mut self,
        c: &P,
        holes: &[(usize, Hole)],
    ) -> Result<(), NetlistError> {
        let pins = c.pins();
        if pins.len() != holes.len() {
            return Err(NetlistError::WrongLegCount {
                expected: pins.len(),
                got: holes.len(),
            });
        }
        let mut trial = self.clone();
        for (p, (bb, h)) in pins.iter().zip(holes) {
            trial.insert_leg(p.clone(), *bb, *h)?;
        }
        *self = trial;
        Ok(())
    }

    /// Net id of a node, if it is known.
    pub fn net_of(&self, n: &Node) -> Option<NetId> {
        let i = *self.index.get(n)?;
        self.net_ids
            .get_or_init(|| self.compute_net_ids())
            .get(i)
            .copied()
    }

    /// NetId per node index; same assignment as [`Self::nets`].
    fn compute_net_ids(&self) -> Vec<NetId> {
        let (_, map) = self.nets_internal();
        (0..self.nodes.len()).map(|i| map[&self.find(i)]).collect()
    }

    pub fn same_net(&self, a: &Node, b: &Node) -> bool {
        match (self.index.get(a), self.index.get(b)) {
            (Some(&x), Some(&y)) => self.find(x) == self.find(y),
            _ => false,
        }
    }

    fn nets_internal(&self) -> (Vec<Net>, HashMap<usize, NetId>) {
        let mut groups: HashMap<usize, Vec<Node>> = HashMap::new();
        for (i, n) in self.nodes.iter().enumerate() {
            groups.entry(self.find(i)).or_default().push(n.clone());
        }
        let mut lists: Vec<(usize, Vec<Node>)> = groups.into_iter().collect();
        for (_, m) in lists.iter_mut() {
            m.sort();
        }
        lists.sort_by(|a, b| a.1[0].cmp(&b.1[0]));
        let mut map = HashMap::new();
        let nets = lists
            .into_iter()
            .enumerate()
            .map(|(id, (root, members))| {
                map.insert(root, id);
                Net { id, members }
            })
            .collect();
        (nets, map)
    }

    /// All nets (including single-node ones), with stable ids.
    pub fn nets(&self) -> Vec<Net> {
        self.nets_internal().0
    }

    /// Power names (GND, 5V, 3V3, VIN) of board pins on this net.
    pub fn power_names(&self, id: NetId) -> Vec<String> {
        let nets = self.nets();
        nets.get(id)
            .map(|n| {
                n.members
                    .iter()
                    .filter_map(|m| match m {
                        Node::BoardPin(p) if POWER_NAMES.contains(&p.as_str()) => Some(p.clone()),
                        _ => None,
                    })
                    .collect()
            })
            .unwrap_or_default()
    }

    /// Net carrying the board pin with this name (e.g. "GND").
    pub fn named_net(&self, name: &str) -> Option<NetId> {
        self.net_of(&Node::BoardPin(name.to_string()))
    }
}

/// Pin names for a board's headers: `Header.pins` when given, otherwise
/// `"<header>.<index>"` (0-based). Boards without layout give an empty list.
pub fn board_pin_names(board: &crate::board::Board) -> Vec<String> {
    let Some(l) = &board.layout else {
        return Vec::new();
    };
    let mut v = Vec::new();
    for h in &l.headers {
        if h.pins.is_empty() {
            let n = h.rows.unwrap_or(1).saturating_mul(h.cols.unwrap_or(1));
            v.extend((0..n).map(|i| format!("{}.{}", h.name, i)));
        } else {
            v.extend(h.pins.iter().cloned());
        }
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::circuit::breadboard::Breadboard;

    /// Pre-optimisation implementation: rebuild every net on each call.
    fn old_net_of(n: &Netlist, node: &Node) -> Option<NetId> {
        let i = *n.index.get(node)?;
        let root = n.find(i);
        n.nets_internal().1.get(&root).copied()
    }

    fn check(n: &Netlist) {
        for node in &n.nodes {
            assert_eq!(n.net_of(node), old_net_of(n, node), "{node:?}");
        }
        assert_eq!(n.net_of(&Node::BoardPin("NOPE".into())), None);
        for net in n.nets() {
            for m in &net.members {
                assert_eq!(n.net_of(m), Some(net.id));
            }
        }
    }

    #[test]
    fn net_of_matches_old_implementation() {
        let h = |c, r| Node::Hole {
            breadboard: 0,
            hole: Hole::strip(c, r),
        };
        let mut n = Netlist::new();
        check(&n);
        n.add_breadboard(Breadboard::full());
        n.add_breadboard(Breadboard::full_split());
        for p in ["GND", "5V", "D13", "A0"] {
            n.add_board_pin(p);
        }
        check(&n);
        // The cache must be invalidated by later mutations.
        n.add_wire(h('a', 1), h('a', 10)).unwrap();
        n.add_wire(h('j', 5), Node::BoardPin("GND".into())).unwrap();
        n.add_wire(h('b', 20), Node::BoardPin("5V".into())).unwrap();
        check(&n);
        n.insert_leg(PinRef::new("R1", "1"), 0, Hole::strip('c', 30))
            .unwrap();
        n.insert_leg(PinRef::new("R1", "2"), 0, Hole::strip('c', 31))
            .unwrap();
        check(&n);
        let c = n.clone();
        check(&c);
        assert_eq!(c.nets(), n.nets());
    }

    #[test]
    #[ignore]
    fn bench_net_of() {
        let mut n = Netlist::new();
        n.add_breadboard(Breadboard::full());
        n.add_board_pin("GND");
        let node = Node::Hole {
            breadboard: 0,
            hole: Hole::strip('e', 30),
        };
        let iters = 20_000;
        let t = std::time::Instant::now();
        for _ in 0..iters {
            std::hint::black_box(n.net_of(std::hint::black_box(&node)));
        }
        eprintln!(
            "net_of: {:.0} ns/call",
            t.elapsed().as_nanos() as f64 / iters as f64
        );
        let t = std::time::Instant::now();
        for _ in 0..200 {
            std::hint::black_box(old_net_of(&n, std::hint::black_box(&node)));
        }
        eprintln!(
            "old net_of: {:.0} ns/call",
            t.elapsed().as_nanos() as f64 / 200.0
        );
    }
}
