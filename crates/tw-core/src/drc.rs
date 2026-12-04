//! The design-rule checker. See `docs/SPEC.md` §4 for every rule.
//!
//! The checker is the definition of a legal board: the scorer counts a
//! board as passing only when this module reports nothing. All
//! comparisons are exact, and a gap exactly equal to the required minimum
//! is legal.

use crate::board::{Board, KeepoutKind, Layer, LayerSpan, MAX_LAYERS};
use crate::geom::{dist2, point_rect_within, seg_rect_within, Cmp, Pt};
use crate::notimpl::NotImplemented;
use crate::spatial::{build_grid, copper_of, Copper, ItemRef};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Rule {
    /// Copper of two different nets closer than the required clearance.
    Clearance,
    /// Track narrower than its net class allows.
    TrackWidth,
    /// Via diameter or drill below the board minimum.
    ViaSize,
    /// Copper ring around a plated hole thinner than the board minimum.
    AnnularRing,
    /// Two drilled holes closer than the hole clearance.
    HoleClearance,
    /// Copper closer to the outline than the edge clearance.
    EdgeClearance,
    /// Copper inside a no-copper keep-out, or a via in a no-via keep-out.
    Keepout,
    /// Object on a layer the board does not have, or a span with from > to.
    LayerRange,
    /// Object referring to a net or class that does not exist.
    BadReference,
}

impl Rule {
    pub fn code(&self) -> &'static str {
        match self {
            Rule::Clearance => "clearance",
            Rule::TrackWidth => "track-width",
            Rule::ViaSize => "via-size",
            Rule::AnnularRing => "annular-ring",
            Rule::HoleClearance => "hole-clearance",
            Rule::EdgeClearance => "edge-clearance",
            Rule::Keepout => "keepout",
            Rule::LayerRange => "layer-range",
            Rule::BadReference => "bad-reference",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Violation {
    pub rule: Rule,
    pub layer: Option<Layer>,
    /// A point near the problem, for display.
    pub at: Pt,
    pub a: ItemRef,
    /// The other item, for pairwise rules.
    pub b: Option<ItemRef>,
    /// Index of the keep-out, for keep-out violations.
    pub keepout: Option<u32>,
}

#[derive(Debug, Clone, Default)]
pub struct Report {
    pub violations: Vec<Violation>,
}

impl Report {
    pub fn is_clean(&self) -> bool {
        self.violations.is_empty()
    }
    pub fn count(&self, r: Rule) -> usize {
        self.violations.iter().filter(|v| v.rule == r).count()
    }
}

fn v(rule: Rule, layer: Option<Layer>, at: Pt, a: ItemRef, b: Option<ItemRef>) -> Violation {
    Violation { rule, layer, at, a, b, keepout: None }
}

/// Run every rule over the whole board. Violations come back sorted, so
/// the same board always yields the same report.
pub fn check(board: &Board) -> Report {
    let mut out = Vec::new();
    let copper = copper_of(board);
    if !check_references(board, &copper, &mut out) {
        // With dangling references the remaining rules cannot be trusted.
        return finish(out);
    }
    check_sizes(board, &mut out);
    check_edges(board, &copper, &mut out);
    check_keepouts(board, &copper, &mut out);
    check_clearance(board, &copper, &mut out);
    check_holes(board, &mut out);
    finish(out)
}

fn finish(mut out: Vec<Violation>) -> Report {
    out.sort_by(|x, y| (x.rule, x.a, x.b, x.keepout, x.layer).cmp(&(y.rule, y.a, y.b, y.keepout, y.layer)));
    out.dedup();
    Report { violations: out }
}

fn check_references(board: &Board, copper: &[Copper], out: &mut Vec<Violation>) -> bool {
    let mut ok = true;
    if board.layers == 0 || board.layers > MAX_LAYERS {
        ok = false;
    }
    for n in &board.nets {
        if n.class as usize >= board.classes.len() {
            ok = false;
        }
    }
    for c in copper {
        if c.net as usize >= board.nets.len() {
            out.push(v(Rule::BadReference, None, c.a, c.item, None));
            ok = false;
            continue;
        }
        if c.span.from > c.span.to || c.span.to >= board.layers {
            out.push(v(Rule::LayerRange, Some(c.span.to), c.a, c.item, None));
            ok = false;
        }
    }
    for k in &board.keepouts {
        if k.span.from > k.span.to || k.span.to >= board.layers {
            ok = false;
        }
    }
    for g in &board.groups {
        if g.nets.iter().any(|&n| n as usize >= board.nets.len()) {
            ok = false;
        }
    }
    ok
}

fn check_sizes(board: &Board, out: &mut Vec<Violation>) {
    let r = &board.rules;
    for (i, t) in board.tracks.iter().enumerate() {
        if t.width < board.class_of(t.net).width {
            out.push(v(Rule::TrackWidth, Some(t.layer), t.a, ItemRef::Track(i as u32), None));
        }
    }
    for (i, w) in board.vias.iter().enumerate() {
        let id = ItemRef::Via(i as u32);
        if w.diameter < r.via_diameter_min || w.drill < r.via_drill_min {
            out.push(v(Rule::ViaSize, None, w.at, id, None));
        }
        if w.diameter - w.drill < 2 * r.annular_min {
            out.push(v(Rule::AnnularRing, None, w.at, id, None));
        }
    }
    for (i, p) in board.pads.iter().enumerate() {
        if p.drill > 0 && p.diameter - p.drill < 2 * r.annular_min {
            out.push(v(Rule::AnnularRing, None, p.at, ItemRef::Pad(i as u32), None));
        }
    }
}

fn check_edges(board: &Board, copper: &[Copper], out: &mut Vec<Violation>) {
    let inner = board.outline.inflate(-board.rules.edge_clearance);
    for c in copper {
        let b = c.bbox();
        if b.min.x < inner.min.x || b.min.y < inner.min.y || b.max.x > inner.max.x || b.max.y > inner.max.y {
            out.push(v(Rule::EdgeClearance, Some(c.span.from), c.a, c.item, None));
        }
    }
}

fn check_keepouts(board: &Board, copper: &[Copper], out: &mut Vec<Violation>) {
    for (ki, k) in board.keepouts.iter().enumerate() {
        for c in copper {
            if !c.span.overlaps(&k.span) {
                continue;
            }
            let applies = match k.kind {
                KeepoutKind::NoCopper => true,
                KeepoutKind::NoVia => matches!(c.item, ItemRef::Via(_)),
            };
            if !applies {
                continue;
            }
            // Touching the boundary is allowed; overlapping it is not.
            let hit = if c.a == c.b {
                point_rect_within(c.a, &k.rect, c.r, Cmp::Less)
            } else {
                seg_rect_within(c.a, c.b, &k.rect, c.r, Cmp::Less)
            };
            if hit {
                let layer = c.span.from.max(k.span.from);
                out.push(Violation { rule: Rule::Keepout, layer: Some(layer), at: c.a, a: c.item, b: None, keepout: Some(ki as u32) });
            }
        }
    }
}

fn check_clearance(board: &Board, copper: &[Copper], out: &mut Vec<Violation>) {
    let reach = board.classes.iter().map(|c| c.clearance).max().unwrap_or(0);
    let grid = build_grid(board, copper, reach);
    let mut stamp = vec![0u32; copper.len()];
    for (i, c) in copper.iter().enumerate() {
        let mark = i as u32 + 1;
        stamp[i] = mark;
        grid.neighbours(c, &mut stamp, mark, |j, layer| {
            let j = j as usize;
            if j <= i {
                return;
            }
            let o = &copper[j];
            if o.net == c.net {
                return;
            }
            let gap = board.clearance_between(c.net, o.net);
            if c.gap_within(o, gap, Cmp::Less) {
                let (a, b) = if c.item <= o.item { (c.item, o.item) } else { (o.item, c.item) };
                out.push(v(Rule::Clearance, Some(layer), c.a, a, Some(b)));
            }
        });
    }
}

fn check_holes(board: &Board, out: &mut Vec<Violation>) {
    // Holes only interact when their layer spans overlap: buried vias in
    // different spans are drilled in different laminations (SPEC §4.6).
    let mut holes: Vec<(ItemRef, Pt, i64, LayerSpan)> = Vec::new();
    for (i, p) in board.pads.iter().enumerate() {
        if p.drill > 0 {
            holes.push((ItemRef::Pad(i as u32), p.at, p.drill / 2, p.span));
        }
    }
    for (i, w) in board.vias.iter().enumerate() {
        holes.push((ItemRef::Via(i as u32), w.at, w.drill / 2, w.span));
    }
    // Sweep along x: only holes within reach in x can conflict.
    holes.sort_by_key(|h| (h.1.x, h.1.y, h.0));
    let maxr = holes.iter().map(|h| h.2).max().unwrap_or(0);
    let reach = board.rules.hole_clearance + 2 * maxr;
    for i in 0..holes.len() {
        let (ia, pa, ra, sa) = holes[i];
        for &(ib, pb, rb, sb) in &holes[i + 1..] {
            if pb.x - pa.x >= reach {
                break;
            }
            if !sa.overlaps(&sb) {
                continue;
            }
            let lim = (board.rules.hole_clearance + ra + rb) as i128;
            if dist2(pa, pb) < lim * lim {
                let (a, b) = if ia <= ib { (ia, ib) } else { (ib, ia) };
                out.push(v(Rule::HoleClearance, None, pa, a, Some(b)));
            }
        }
    }
}

/// Re-check only the area touched by an edit, reusing the previous report
/// for the rest of the board. Needed by the router's inner loop and the
/// viewer's live checking.
pub fn check_incremental(_board: &Board, _previous: &Report, _changed: &[ItemRef]) -> Result<Report, NotImplemented> {
    Err(NotImplemented::new("TW-305", "incremental design-rule check"))
}
