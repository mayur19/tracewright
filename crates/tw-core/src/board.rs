//! The board model. See `docs/SPEC.md` §2.

use crate::geom::{seg_len, Pt, Rect};

pub type NetId = u32;
pub type Layer = u8;

/// Most copper layers a board may have.
pub const MAX_LAYERS: u8 = 32;

/// An inclusive range of copper layers, `from <= to`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct LayerSpan {
    pub from: Layer,
    pub to: Layer,
}

impl LayerSpan {
    pub const fn new(from: Layer, to: Layer) -> LayerSpan {
        LayerSpan { from, to }
    }
    pub const fn single(l: Layer) -> LayerSpan {
        LayerSpan { from: l, to: l }
    }
    pub fn contains(&self, l: Layer) -> bool {
        l >= self.from && l <= self.to
    }
    pub fn overlaps(&self, o: &LayerSpan) -> bool {
        self.from <= o.to && o.from <= self.to
    }
    pub fn iter(&self) -> impl Iterator<Item = Layer> {
        self.from..=self.to
    }
}

/// A named set of electrical rules shared by several nets.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NetClass {
    pub name: String,
    /// Minimum track width for nets in this class.
    pub width: i64,
    /// Minimum copper-to-copper gap to any other net. Between two classes
    /// the larger value applies.
    pub clearance: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Net {
    pub name: String,
    pub class: u16,
}

/// A component pin. `drill == 0` means a surface pad on the layers of
/// `span` (normally one outer layer); otherwise a plated hole through
/// `span`. Pads are circular in format version 1.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pad {
    pub net: NetId,
    pub at: Pt,
    pub diameter: i64,
    pub drill: i64,
    pub span: LayerSpan,
}

/// A straight track segment with round ends.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Track {
    pub net: NetId,
    pub layer: Layer,
    pub a: Pt,
    pub b: Pt,
    pub width: i64,
}

impl Track {
    pub fn length(&self) -> f64 {
        seg_len(self.a, self.b)
    }
}

/// A plated hole joining copper on every layer of `span`. A span that
/// does not reach an outer layer is a buried via; one that reaches only
/// one outer layer is a blind via.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Via {
    pub net: NetId,
    pub at: Pt,
    pub diameter: i64,
    pub drill: i64,
    pub span: LayerSpan,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum KeepoutKind {
    /// No copper of any kind on the covered layers.
    NoCopper,
    /// Tracks may cross; vias may not touch the area.
    NoVia,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Keepout {
    pub rect: Rect,
    pub span: LayerSpan,
    pub kind: KeepoutKind,
}

/// Nets whose routed track lengths must agree within `tolerance`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MatchGroup {
    pub name: String,
    pub nets: Vec<NetId>,
    pub tolerance: i64,
}

/// Board-wide manufacturing rules.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rules {
    pub via_diameter_min: i64,
    pub via_drill_min: i64,
    /// Minimum copper ring around any plated hole: (diameter - drill) / 2.
    pub annular_min: i64,
    /// Minimum edge-to-edge gap between any two drilled holes.
    pub hole_clearance: i64,
    /// Minimum gap between copper and the board outline.
    pub edge_clearance: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Board {
    pub name: String,
    pub outline: Rect,
    pub layers: u8,
    pub rules: Rules,
    pub classes: Vec<NetClass>,
    pub nets: Vec<Net>,
    pub pads: Vec<Pad>,
    pub tracks: Vec<Track>,
    pub vias: Vec<Via>,
    pub keepouts: Vec<Keepout>,
    pub groups: Vec<MatchGroup>,
}

impl Board {
    pub fn class_of(&self, net: NetId) -> &NetClass {
        &self.classes[self.nets[net as usize].class as usize]
    }

    /// Required copper gap between two nets: the larger class clearance.
    pub fn clearance_between(&self, a: NetId, b: NetId) -> i64 {
        self.class_of(a).clearance.max(self.class_of(b).clearance)
    }

    pub fn all_layers(&self) -> LayerSpan {
        LayerSpan::new(0, self.layers - 1)
    }

    /// Pads grouped by net, in pad order.
    pub fn pads_by_net(&self) -> Vec<Vec<usize>> {
        let mut v = vec![Vec::new(); self.nets.len()];
        for (i, p) in self.pads.iter().enumerate() {
            v[p.net as usize].push(i);
        }
        v
    }

    /// Number of pin-to-pin connections the router must make: for every
    /// net with k pads, k - 1.
    pub fn connection_count(&self) -> usize {
        self.pads_by_net().iter().map(|p| p.len().saturating_sub(1)).sum()
    }

    /// Total routed track length per net, in nanometres.
    pub fn net_lengths(&self) -> Vec<f64> {
        let mut v = vec![0.0; self.nets.len()];
        for t in &self.tracks {
            v[t.net as usize] += t.length();
        }
        v
    }

    /// The same board with every track and via removed.
    pub fn stripped(&self) -> Board {
        Board { tracks: Vec::new(), vias: Vec::new(), ..self.clone() }
    }
}
