//! A stable 64-bit fingerprint of a board's contents (FNV-1a over a fixed
//! field order). Used to pin generator output in tests.

use crate::board::{Board, KeepoutKind};

pub struct Fnv(u64);

impl Default for Fnv {
    fn default() -> Self {
        Fnv(0xcbf2_9ce4_8422_2325)
    }
}

impl Fnv {
    pub fn bytes(&mut self, b: &[u8]) {
        for &x in b {
            self.0 ^= x as u64;
            self.0 = self.0.wrapping_mul(0x0000_0100_0000_01b3);
        }
    }
    pub fn i64(&mut self, v: i64) {
        self.bytes(&v.to_le_bytes());
    }
    pub fn u64(&mut self, v: u64) {
        self.bytes(&v.to_le_bytes());
    }
    pub fn str(&mut self, s: &str) {
        self.u64(s.len() as u64);
        self.bytes(s.as_bytes());
    }
    pub fn finish(&self) -> u64 {
        self.0
    }
}

pub fn board(b: &Board) -> u64 {
    let mut h = Fnv::default();
    h.str(&b.name);
    for v in [b.outline.min.x, b.outline.min.y, b.outline.max.x, b.outline.max.y, b.layers as i64] {
        h.i64(v);
    }
    let r = &b.rules;
    for v in [r.via_diameter_min, r.via_drill_min, r.annular_min, r.hole_clearance, r.edge_clearance] {
        h.i64(v);
    }
    h.u64(b.classes.len() as u64);
    for c in &b.classes {
        h.str(&c.name);
        h.i64(c.width);
        h.i64(c.clearance);
    }
    h.u64(b.nets.len() as u64);
    for n in &b.nets {
        h.str(&n.name);
        h.i64(n.class as i64);
    }
    h.u64(b.pads.len() as u64);
    for p in &b.pads {
        for v in [p.net as i64, p.at.x, p.at.y, p.diameter, p.drill, p.span.from as i64, p.span.to as i64] {
            h.i64(v);
        }
    }
    h.u64(b.tracks.len() as u64);
    for t in &b.tracks {
        for v in [t.net as i64, t.layer as i64, t.a.x, t.a.y, t.b.x, t.b.y, t.width] {
            h.i64(v);
        }
    }
    h.u64(b.vias.len() as u64);
    for w in &b.vias {
        for v in [w.net as i64, w.at.x, w.at.y, w.diameter, w.drill, w.span.from as i64, w.span.to as i64] {
            h.i64(v);
        }
    }
    h.u64(b.keepouts.len() as u64);
    for k in &b.keepouts {
        let kind = match k.kind {
            KeepoutKind::NoCopper => 0,
            KeepoutKind::NoVia => 1,
        };
        for v in [k.rect.min.x, k.rect.min.y, k.rect.max.x, k.rect.max.y, k.span.from as i64, k.span.to as i64, kind] {
            h.i64(v);
        }
    }
    h.u64(b.groups.len() as u64);
    for g in &b.groups {
        h.str(&g.name);
        h.i64(g.tolerance);
        h.u64(g.nets.len() as u64);
        for &n in &g.nets {
            h.i64(n as i64);
        }
    }
    h.finish()
}
