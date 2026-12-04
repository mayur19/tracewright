//! Exact geometry on integer nanometre coordinates.
//!
//! Every predicate here is exact. Squared distances are computed in `i128`;
//! with coordinates bounded by `MAX_COORD` (one metre) no intermediate
//! value can overflow.

/// Largest absolute coordinate the geometry code accepts: one metre.
pub const MAX_COORD: i64 = 1_000_000_000;

/// Nanometres per millimetre.
pub const NM_PER_MM: i64 = 1_000_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub struct Pt {
    pub x: i64,
    pub y: i64,
}

impl Pt {
    pub const fn new(x: i64, y: i64) -> Pt {
        Pt { x, y }
    }
}

/// Axis-aligned rectangle, closed on all sides. `min` is lower-left.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Rect {
    pub min: Pt,
    pub max: Pt,
}

impl Rect {
    pub fn new(x0: i64, y0: i64, x1: i64, y1: i64) -> Rect {
        Rect { min: Pt::new(x0.min(x1), y0.min(y1)), max: Pt::new(x0.max(x1), y0.max(y1)) }
    }
    pub fn contains(&self, p: Pt) -> bool {
        p.x >= self.min.x && p.x <= self.max.x && p.y >= self.min.y && p.y <= self.max.y
    }
    /// Strictly inside, not on the boundary.
    pub fn contains_strict(&self, p: Pt) -> bool {
        p.x > self.min.x && p.x < self.max.x && p.y > self.min.y && p.y < self.max.y
    }
    pub fn inflate(&self, d: i64) -> Rect {
        Rect { min: Pt::new(self.min.x - d, self.min.y - d), max: Pt::new(self.max.x + d, self.max.y + d) }
    }
    pub fn width(&self) -> i64 {
        self.max.x - self.min.x
    }
    pub fn height(&self) -> i64 {
        self.max.y - self.min.y
    }
    pub fn corners(&self) -> [Pt; 4] {
        [self.min, Pt::new(self.max.x, self.min.y), self.max, Pt::new(self.min.x, self.max.y)]
    }
}

#[inline]
fn sq(v: i128) -> i128 {
    v * v
}

#[inline]
pub fn dist2(a: Pt, b: Pt) -> i128 {
    sq((a.x - b.x) as i128) + sq((a.y - b.y) as i128)
}

/// How a squared distance is compared against a limit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cmp {
    /// distance < limit
    Less,
    /// distance <= limit
    LessEq,
}

#[inline]
fn cmp(lhs: i128, rhs: i128, c: Cmp) -> bool {
    match c {
        Cmp::Less => lhs < rhs,
        Cmp::LessEq => lhs <= rhs,
    }
}

/// Is the distance from point `p` to segment `ab` below (or at) `lim`?
/// A degenerate segment (a == b) is treated as a point.
pub fn point_seg_within(p: Pt, a: Pt, b: Pt, lim: i64, c: Cmp) -> bool {
    let abx = (b.x - a.x) as i128;
    let aby = (b.y - a.y) as i128;
    let apx = (p.x - a.x) as i128;
    let apy = (p.y - a.y) as i128;
    let lim2 = sq(lim as i128);
    let t = apx * abx + apy * aby;
    if t <= 0 {
        return cmp(sq(apx) + sq(apy), lim2, c);
    }
    let len2 = sq(abx) + sq(aby);
    if t >= len2 {
        return cmp(dist2(p, b), lim2, c);
    }
    // Perpendicular distance squared is (|ap|^2 * len2 - t^2) / len2.
    let num = (sq(apx) + sq(apy)) * len2 - sq(t);
    cmp(num, lim2 * len2, c)
}

/// Sign of the cross product (b - a) x (c - a).
#[inline]
pub fn orient(a: Pt, b: Pt, c: Pt) -> i32 {
    let v = (b.x - a.x) as i128 * (c.y - a.y) as i128 - (b.y - a.y) as i128 * (c.x - a.x) as i128;
    v.signum() as i32
}

#[inline]
fn on_segment(a: Pt, b: Pt, p: Pt) -> bool {
    p.x >= a.x.min(b.x) && p.x <= a.x.max(b.x) && p.y >= a.y.min(b.y) && p.y <= a.y.max(b.y)
}

/// Do closed segments `ab` and `cd` share at least one point?
pub fn segs_intersect(a: Pt, b: Pt, c: Pt, d: Pt) -> bool {
    let o1 = orient(a, b, c);
    let o2 = orient(a, b, d);
    let o3 = orient(c, d, a);
    let o4 = orient(c, d, b);
    if o1 != o2 && o3 != o4 {
        return true;
    }
    (o1 == 0 && on_segment(a, b, c))
        || (o2 == 0 && on_segment(a, b, d))
        || (o3 == 0 && on_segment(c, d, a))
        || (o4 == 0 && on_segment(c, d, b))
}

/// Is the distance between segments `ab` and `cd` below (or at) `lim`?
pub fn seg_seg_within(a: Pt, b: Pt, c: Pt, d: Pt, lim: i64, m: Cmp) -> bool {
    if segs_intersect(a, b, c, d) {
        return match m {
            Cmp::Less => lim > 0,
            Cmp::LessEq => lim >= 0,
        };
    }
    point_seg_within(a, c, d, lim, m)
        || point_seg_within(b, c, d, lim, m)
        || point_seg_within(c, a, b, lim, m)
        || point_seg_within(d, a, b, lim, m)
}

/// Is the distance from segment `ab` to the closed rectangle `r` below
/// (or at) `lim`? A segment touching or inside the rectangle has distance 0.
pub fn seg_rect_within(a: Pt, b: Pt, r: &Rect, lim: i64, m: Cmp) -> bool {
    let zero_ok = match m {
        Cmp::Less => lim > 0,
        Cmp::LessEq => lim >= 0,
    };
    if r.contains(a) || r.contains(b) {
        return zero_ok;
    }
    let k = r.corners();
    for i in 0..4 {
        if seg_seg_within(a, b, k[i], k[(i + 1) % 4], lim, m) {
            return true;
        }
    }
    false
}

/// Is the distance from point `p` to the closed rectangle `r` below (or
/// at) `lim`?
pub fn point_rect_within(p: Pt, r: &Rect, lim: i64, m: Cmp) -> bool {
    let cx = p.x.clamp(r.min.x, r.max.x);
    let cy = p.y.clamp(r.min.y, r.max.y);
    cmp(dist2(p, Pt::new(cx, cy)), sq(lim as i128), m)
}

/// Euclidean length of a segment in nanometres, as a float.
pub fn seg_len(a: Pt, b: Pt) -> f64 {
    (dist2(a, b) as f64).sqrt()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn point_segment_exact_boundary() {
        let a = Pt::new(0, 0);
        let b = Pt::new(1000, 0);
        // Point 300 above the middle: distance exactly 300.
        assert!(!point_seg_within(Pt::new(500, 300), a, b, 300, Cmp::Less));
        assert!(point_seg_within(Pt::new(500, 300), a, b, 300, Cmp::LessEq));
        assert!(point_seg_within(Pt::new(500, 299), a, b, 300, Cmp::Less));
        // Beyond the end: distance to b is 5 (3-4-5).
        assert!(!point_seg_within(Pt::new(1003, 4), a, b, 5, Cmp::Less));
        assert!(point_seg_within(Pt::new(1003, 4), a, b, 5, Cmp::LessEq));
    }

    #[test]
    fn diagonal_segment_distance() {
        // Segment along y = x; point (0, 10) is 10/sqrt(2) ~ 7.07 away.
        let a = Pt::new(-100, -100);
        let b = Pt::new(100, 100);
        assert!(point_seg_within(Pt::new(0, 10), a, b, 8, Cmp::Less));
        assert!(!point_seg_within(Pt::new(0, 10), a, b, 7, Cmp::Less));
    }

    #[test]
    fn intersections() {
        let o = Pt::new(0, 0);
        assert!(segs_intersect(o, Pt::new(10, 10), Pt::new(0, 10), Pt::new(10, 0)));
        assert!(segs_intersect(o, Pt::new(10, 0), Pt::new(10, 0), Pt::new(20, 5)));
        assert!(segs_intersect(o, Pt::new(10, 0), Pt::new(5, 0), Pt::new(20, 0)));
        assert!(!segs_intersect(o, Pt::new(10, 0), Pt::new(11, 0), Pt::new(20, 0)));
        assert!(!segs_intersect(o, Pt::new(10, 0), Pt::new(0, 1), Pt::new(10, 1)));
    }

    #[test]
    fn segment_rect() {
        let r = Rect::new(0, 0, 100, 100);
        assert!(seg_rect_within(Pt::new(-50, 50), Pt::new(150, 50), &r, 1, Cmp::Less));
        assert!(!seg_rect_within(Pt::new(-50, 110), Pt::new(150, 110), &r, 10, Cmp::Less));
        assert!(seg_rect_within(Pt::new(-50, 110), Pt::new(150, 110), &r, 10, Cmp::LessEq));
        // Corner case: diagonal passing near a corner at distance 5*sqrt(2).
        assert!(seg_rect_within(Pt::new(110, 100), Pt::new(100, 110), &r, 8, Cmp::Less));
        assert!(!seg_rect_within(Pt::new(110, 100), Pt::new(100, 110), &r, 7, Cmp::Less));
    }

    #[test]
    fn large_coordinates_do_not_overflow() {
        let a = Pt::new(-MAX_COORD, -MAX_COORD);
        let b = Pt::new(MAX_COORD, MAX_COORD);
        let p = Pt::new(MAX_COORD, -MAX_COORD);
        assert!(point_seg_within(p, a, b, MAX_COORD * 2, Cmp::Less));
        assert!(!point_seg_within(p, a, b, MAX_COORD, Cmp::Less));
    }
}
