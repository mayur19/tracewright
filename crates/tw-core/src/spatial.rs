//! Copper items flattened into shapes, and a per-layer bucket grid used
//! to find nearby pairs. Shared by the design-rule checker and the scorer.

use crate::board::{Board, LayerSpan, NetId};
use crate::geom::{point_seg_within, seg_seg_within, dist2, Cmp, Pt, Rect};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ItemRef {
    Pad(u32),
    Track(u32),
    Via(u32),
}

/// A copper shape: a segment with round ends of radius `r`, or a disc
/// (a segment with `a == b`).
#[derive(Debug, Clone, Copy)]
pub struct Copper {
    pub item: ItemRef,
    pub net: NetId,
    pub span: LayerSpan,
    pub a: Pt,
    pub b: Pt,
    pub r: i64,
}

impl Copper {
    pub fn bbox(&self) -> Rect {
        Rect::new(self.a.x, self.a.y, self.b.x, self.b.y).inflate(self.r)
    }

    /// Is the edge-to-edge gap between the two shapes below (or at) `gap`?
    /// A negative edge distance (overlap) always counts as below.
    pub fn gap_within(&self, o: &Copper, gap: i64, m: Cmp) -> bool {
        let lim = gap + self.r + o.r;
        let sp = self.a == self.b;
        let op = o.a == o.b;
        match (sp, op) {
            (true, true) => {
                let l2 = (lim as i128) * (lim as i128);
                let d = dist2(self.a, o.a);
                match m {
                    Cmp::Less => d < l2,
                    Cmp::LessEq => d <= l2,
                }
            }
            (true, false) => point_seg_within(self.a, o.a, o.b, lim, m),
            (false, true) => point_seg_within(o.a, self.a, self.b, lim, m),
            (false, false) => seg_seg_within(self.a, self.b, o.a, o.b, lim, m),
        }
    }
}

/// Flatten every pad, track and via of a board into copper shapes.
pub fn copper_of(board: &Board) -> Vec<Copper> {
    let mut v = Vec::with_capacity(board.pads.len() + board.tracks.len() + board.vias.len());
    for (i, p) in board.pads.iter().enumerate() {
        v.push(Copper { item: ItemRef::Pad(i as u32), net: p.net, span: p.span, a: p.at, b: p.at, r: p.diameter / 2 });
    }
    for (i, t) in board.tracks.iter().enumerate() {
        v.push(Copper { item: ItemRef::Track(i as u32), net: t.net, span: LayerSpan::single(t.layer), a: t.a, b: t.b, r: t.width / 2 });
    }
    for (i, w) in board.vias.iter().enumerate() {
        v.push(Copper { item: ItemRef::Via(i as u32), net: w.net, span: w.span, a: w.at, b: w.at, r: w.diameter / 2 });
    }
    v
}

/// Uniform bucket grid per layer over the board outline. Items outside the
/// outline land in the edge buckets, so nothing is ever lost.
pub struct Grid {
    origin: Pt,
    cell: i64,
    nx: i64,
    ny: i64,
    layers: usize,
    buckets: Vec<Vec<u32>>,
}

impl Grid {
    pub fn new(outline: Rect, layers: u8, cell: i64) -> Grid {
        let cell = cell.max(1);
        let nx = (outline.width() / cell + 1).max(1);
        let ny = (outline.height() / cell + 1).max(1);
        let layers = layers.max(1) as usize;
        Grid { origin: outline.min, cell, nx, ny, layers, buckets: vec![Vec::new(); (nx * ny) as usize * layers] }
    }

    fn range(&self, r: &Rect) -> (i64, i64, i64, i64) {
        let cx = |x: i64| ((x - self.origin.x).div_euclid(self.cell)).clamp(0, self.nx - 1);
        let cy = |y: i64| ((y - self.origin.y).div_euclid(self.cell)).clamp(0, self.ny - 1);
        (cx(r.min.x), cy(r.min.y), cx(r.max.x), cy(r.max.y))
    }

    fn idx(&self, layer: usize, x: i64, y: i64) -> usize {
        (layer * (self.nx * self.ny) as usize) + (y * self.nx + x) as usize
    }

    pub fn insert(&mut self, id: u32, c: &Copper, reach: i64) {
        let (x0, y0, x1, y1) = self.range(&c.bbox().inflate(reach));
        for l in c.span.iter() {
            let l = l as usize;
            if l >= self.layers {
                continue;
            }
            for y in y0..=y1 {
                for x in x0..=x1 {
                    let i = self.idx(l, x, y);
                    self.buckets[i].push(id);
                }
            }
        }
    }

    /// Call `f(j, layer)` once for every item `j` sharing a bucket with
    /// item `c` on a layer in `c.span`. Duplicates are removed with `stamp`
    /// (one entry per item, initially zero) and the caller-chosen `mark`.
    pub fn neighbours(&self, c: &Copper, stamp: &mut [u32], mark: u32, mut f: impl FnMut(u32, u8)) {
        let (x0, y0, x1, y1) = self.range(&c.bbox());
        for l in c.span.iter() {
            if l as usize >= self.layers {
                continue;
            }
            for y in y0..=y1 {
                for x in x0..=x1 {
                    for &j in &self.buckets[self.idx(l as usize, x, y)] {
                        if stamp[j as usize] != mark {
                            stamp[j as usize] = mark;
                            f(j, l);
                        }
                    }
                }
            }
        }
    }
}

/// Build a grid holding every copper shape, inflated by `reach` so that
/// any pair closer than `reach` shares a bucket.
pub fn build_grid(board: &Board, copper: &[Copper], reach: i64) -> Grid {
    let cell = (1_000_000i64).max(reach * 4);
    let mut g = Grid::new(board.outline, board.layers, cell);
    for (i, c) in copper.iter().enumerate() {
        g.insert(i as u32, c, reach);
    }
    g
}
