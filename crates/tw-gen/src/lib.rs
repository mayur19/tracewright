//! Seeded generator of boards that are known to be routable.
//!
//! The generator routes first and strips afterwards: it lays down a
//! complete, rule-clean set of tracks and vias on a hidden grid, places
//! pads at the ends, then hands the router the board without its copper.
//! The stripped-off copper is the *reference solution*. It proves the
//! board can be routed, and the scorer checks it passes (SPEC §6).
//!
//! The reference routes use a fixed pitch and one preferred direction per
//! layer. The router does not know the pitch and may route any way it
//! likes; only the rules in SPEC §4 count.

pub mod profile;
pub mod rng;

use profile::Profile;
use rng::Rng;
use tw_core::board::*;
use tw_core::geom::{Pt, Rect};

/// Hidden routing pitch of the reference solution, nanometres.
pub const PITCH: i64 = 250_000;
pub const PAD_DIAMETER: i64 = 150_000;
pub const PAD_DRILL: i64 = 75_000;
pub const VIA_DIAMETER: i64 = 150_000;
pub const VIA_DRILL: i64 = 75_000;
/// Tolerance of every generated length-matched group: 0.1 mm.
pub const MATCH_TOLERANCE: i64 = 100_000;

pub const CLASS_SIGNAL: u16 = 0;
pub const CLASS_POWER: u16 = 1;
pub const CLASS_FAST: u16 = 2;

pub fn classes() -> Vec<NetClass> {
    vec![
        NetClass { name: "signal".into(), width: 100_000, clearance: 100_000 },
        NetClass { name: "power".into(), width: 150_000, clearance: 100_000 },
        NetClass { name: "fast".into(), width: 100_000, clearance: 100_000 },
    ]
}

pub fn rules() -> Rules {
    Rules { via_diameter_min: 150_000, via_drill_min: 75_000, annular_min: 37_500, hole_clearance: 150_000, edge_clearance: 250_000 }
}

#[derive(Debug, Clone)]
pub struct Generated {
    /// The board with its reference copper in place.
    pub solved: Board,
    pub profile: Profile,
    pub seed: u64,
}

impl Generated {
    /// What the router receives: pads, nets, rules, keep-outs, groups.
    pub fn problem(&self) -> Board {
        self.solved.stripped()
    }
}

#[derive(Debug)]
pub struct GenError(pub String);

impl std::fmt::Display for GenError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "generator: {}", self.0)
    }
}

impl std::error::Error for GenError {}

/// Grid side length in cells for a profile. Chosen so that pads take
/// about a sixth of each layer and reference tracks a little less.
pub fn grid_side(p: &Profile) -> i64 {
    let area = p.connections as f64 * (8.0 + 100.0 / p.layers as f64);
    (area.sqrt().ceil() as i64).max(24)
}

/// Longest straight run of a reference segment, in cells.
fn max_run(side: i64) -> i64 {
    (side / 6).clamp(4, 40)
}

struct Grid {
    side: i64,
    layers: u8,
    occ: Vec<u32>,
    vias: Vec<u32>,
}

impl Grid {
    fn idx(&self, x: i64, y: i64) -> usize {
        (y * self.side + x) as usize
    }
    fn inside(&self, x: i64, y: i64) -> bool {
        x >= 2 && y >= 2 && x < self.side - 2 && y < self.side - 2
    }
    fn free(&self, x: i64, y: i64, mask: u32) -> bool {
        self.inside(x, y) && self.occ[self.idx(x, y)] & mask == 0
    }
    fn all(&self) -> u32 {
        if self.layers >= 32 {
            u32::MAX
        } else {
            (1u32 << self.layers) - 1
        }
    }
    fn center(&self, x: i64, y: i64) -> Pt {
        Pt::new(x * PITCH + PITCH / 2, y * PITCH + PITCH / 2)
    }
}

/// Preferred direction of a layer in the reference solution:
/// even layers run along x, odd layers along y.
fn dir(layer: u8) -> (i64, i64) {
    if layer % 2 == 0 {
        (1, 0)
    } else {
        (0, 1)
    }
}

/// One planned reference route: cells claimed per layer, plus the copper.
#[derive(Default)]
struct Plan {
    claims: Vec<(i64, i64, u32)>,
    via_cells: Vec<(i64, i64, u32)>,
    tracks: Vec<(u8, (i64, i64), (i64, i64))>,
    vias: Vec<((i64, i64), u8, u8)>,
    pads: Vec<((i64, i64), bool)>,
}

impl Plan {
    fn claimed(&self, x: i64, y: i64, mask: u32) -> bool {
        self.claims.iter().any(|&(cx, cy, m)| cx == x && cy == y && m & mask != 0)
    }
}

/// Try to extend `plan` with a straight run on `layer` from `from`,
/// `len` cells long in direction `sign`. Returns the end cell.
fn run(g: &Grid, plan: &mut Plan, layer: u8, from: (i64, i64), len: i64, sign: i64) -> Option<(i64, i64)> {
    let (dx, dy) = dir(layer);
    let m = 1u32 << layer;
    let mut end = from;
    for step in 1..=len {
        let (x, y) = (from.0 + dx * sign * step, from.1 + dy * sign * step);
        if !g.free(x, y, m) || plan.claimed(x, y, m) {
            return None;
        }
        plan.claims.push((x, y, m));
        end = (x, y);
    }
    plan.tracks.push((layer, from, end));
    Some(end)
}

fn claim_pad(g: &Grid, plan: &mut Plan, at: (i64, i64), smd: bool, arriving: Option<u8>) -> bool {
    let m = if smd { 1 } else { g.all() };
    if !g.free(at.0, at.1, m) {
        return false;
    }
    // The track that arrives here already claimed this cell on its own
    // layer. Any other claim by this plan (a via, another run) would put
    // two objects on one spot.
    let own = arriving.map_or(0, |l| 1u32 << l);
    if plan.claimed(at.0, at.1, m & !own) {
        return false;
    }
    plan.claims.push((at.0, at.1, m));
    plan.pads.push((at, smd));
    true
}

fn claim_via(g: &Grid, plan: &mut Plan, at: (i64, i64), from: u8, to: u8, arriving: u8) -> bool {
    let m = ((1u32 << (to + 1)) - 1) & !((1u32 << from) - 1);
    if !g.free(at.0, at.1, m) {
        return false;
    }
    if plan.claimed(at.0, at.1, m & !(1u32 << arriving)) {
        return false;
    }
    plan.claims.push((at.0, at.1, m));
    plan.via_cells.push((at.0, at.1, m));
    plan.vias.push((at, from, to));
    true
}

#[derive(Clone, Copy)]
enum Shape {
    Straight,
    L,
    Z,
}

fn try_route(g: &Grid, rng: &mut Rng, shape: Shape, branch: bool, single_layer_ok: bool) -> Option<Plan> {
    let mut plan = Plan::default();
    let start = (rng.range(2, g.side - 3), rng.range(2, g.side - 3));
    let mr = max_run(g.side);
    let k = rng.below(g.layers as u64 - 1) as u8;
    let s1 = if rng.chance(1, 2) { 1 } else { -1 };
    let s2 = if rng.chance(1, 2) { 1 } else { -1 };
    let s3 = if rng.chance(1, 2) { 1 } else { -1 };
    let end = match shape {
        Shape::Straight => {
            let layer = if single_layer_ok { 0 } else { k };
            let smd = layer == 0 && !branch && rng.chance(1, 2);
            if !claim_pad(g, &mut plan, start, smd, None) {
                return None;
            }
            let l = rng.range(2, mr);
            let e = run(g, &mut plan, layer, start, l, s1)?;
            if !claim_pad(g, &mut plan, e, smd, Some(layer)) {
                return None;
            }
            e
        }
        Shape::L => {
            if !claim_pad(g, &mut plan, start, false, None) {
                return None;
            }
            let l1 = rng.range(2, mr);
            let c = run(g, &mut plan, k, start, l1, s1)?;
            if !claim_via(g, &mut plan, c, k, k + 1, k) {
                return None;
            }
            let l2 = rng.range(2, mr);
            let e = run(g, &mut plan, k + 1, c, l2, s2)?;
            if !claim_pad(g, &mut plan, e, false, Some(k + 1)) {
                return None;
            }
            e
        }
        Shape::Z => {
            if !claim_pad(g, &mut plan, start, false, None) {
                return None;
            }
            let l1 = rng.range(2, mr);
            let c1 = run(g, &mut plan, k, start, l1, s1)?;
            if !claim_via(g, &mut plan, c1, k, k + 1, k) {
                return None;
            }
            let l2 = rng.range(2, mr);
            let c2 = run(g, &mut plan, k + 1, c1, l2, s2)?;
            if !claim_via(g, &mut plan, c2, k, k + 1, k + 1) {
                return None;
            }
            let l3 = rng.range(2, mr);
            let e = run(g, &mut plan, k, c2, l3, s3)?;
            if !claim_pad(g, &mut plan, e, false, Some(k)) {
                return None;
            }
            e
        }
    };
    if branch {
        let layer = rng.below(g.layers as u64) as u8;
        let s = if rng.chance(1, 2) { 1 } else { -1 };
        let l = rng.range(2, mr);
        let c = run(g, &mut plan, layer, end, l, s)?;
        if !claim_pad(g, &mut plan, c, false, Some(layer)) {
            return None;
        }
    }
    Some(plan)
}

/// Generate one board.
pub fn generate(p: &Profile, seed: u64) -> Result<Generated, GenError> {
    if p.layers < 2 || p.layers > 20 {
        return Err(GenError(format!("layers must be 2..=20, got {}", p.layers)));
    }
    let mut rng = Rng::new(seed);
    let side = grid_side(p);
    let mut g = Grid { side, layers: p.layers, occ: vec![0; (side * side) as usize], vias: vec![0; (side * side) as usize] };
    let mut board = Board {
        name: format!("{}-{:016x}", p.name, seed),
        outline: Rect::new(0, 0, side * PITCH, side * PITCH),
        layers: p.layers,
        rules: rules(),
        classes: classes(),
        nets: Vec::new(),
        pads: Vec::new(),
        tracks: Vec::new(),
        vias: Vec::new(),
        keepouts: Vec::new(),
        groups: Vec::new(),
    };
    let mut made = 0usize;
    let mut failures = 0usize;
    let max_failures = 400 * p.connections + 10_000;
    let mut fast_len: Vec<(i64, NetId)> = Vec::new();
    while made < p.connections {
        let remaining = p.connections - made;
        let class = match rng.below(10) {
            0 => CLASS_POWER,
            1 | 2 => CLASS_FAST,
            _ => CLASS_SIGNAL,
        };
        let branch = class != CLASS_FAST && remaining >= 2 && rng.chance(1, 8);
        let shape = match (class, rng.below(10)) {
            (CLASS_FAST, 0..=5) => Shape::L,
            (CLASS_FAST, _) => Shape::Z,
            (_, 0..=2) => Shape::Straight,
            (_, 3..=7) => Shape::L,
            _ => Shape::Z,
        };
        let single = rng.chance(1, 3);
        let Some(plan) = try_route(&g, &mut rng, shape, branch, single) else {
            failures += 1;
            if failures > max_failures {
                return Err(GenError(format!("could not place {} connections after {} attempts", p.connections, failures)));
            }
            continue;
        };
        let net = board.nets.len() as NetId;
        board.nets.push(Net { name: format!("N{}", net + 1), class });
        let width = board.classes[class as usize].width;
        for &(x, y, m) in &plan.claims {
            let i = g.idx(x, y);
            g.occ[i] |= m;
        }
        for &(x, y, m) in &plan.via_cells {
            let i = g.idx(x, y);
            g.vias[i] |= m;
        }
        let mut length = 0i64;
        for &(layer, a, b) in &plan.tracks {
            length += ((a.0 - b.0).abs() + (a.1 - b.1).abs()) * PITCH;
            board.tracks.push(Track { net, layer, a: g.center(a.0, a.1), b: g.center(b.0, b.1), width });
        }
        for &(at, from, to) in &plan.vias {
            board.vias.push(Via { net, at: g.center(at.0, at.1), diameter: VIA_DIAMETER, drill: VIA_DRILL, span: LayerSpan::new(from, to) });
        }
        for &(at, smd) in &plan.pads {
            let (drill, span) = if smd { (0, LayerSpan::single(0)) } else { (PAD_DRILL, LayerSpan::new(0, p.layers - 1)) };
            board.pads.push(Pad { net, at: g.center(at.0, at.1), diameter: PAD_DIAMETER, drill, span });
        }
        if class == CLASS_FAST {
            fast_len.push((length, net));
        }
        made += plan.pads.len() - 1;
    }
    add_groups(&mut board, &mut rng, fast_len);
    add_keepouts(&mut board, &g, &mut rng);
    Ok(Generated { solved: board, profile: *p, seed })
}

/// Group fast nets whose reference lengths are equal, 2 to 8 per group.
fn add_groups(board: &mut Board, rng: &mut Rng, mut fast: Vec<(i64, NetId)>) {
    fast.sort_unstable();
    let mut i = 0;
    while i < fast.len() {
        let mut j = i;
        while j < fast.len() && fast[j].0 == fast[i].0 {
            j += 1;
        }
        let mut k = i;
        while j - k >= 2 {
            let n = (rng.range(2, 8) as usize).min(j - k);
            let nets: Vec<NetId> = fast[k..k + n].iter().map(|f| f.1).collect();
            board.groups.push(MatchGroup { name: format!("G{}", board.groups.len() + 1), nets, tolerance: MATCH_TOLERANCE });
            k += n;
        }
        i = j;
    }
}

/// Drop keep-outs into areas the reference solution left empty.
fn add_keepouts(board: &mut Board, g: &Grid, rng: &mut Rng) {
    let want = (g.side * g.side / 600).max(2) as usize;
    let mut tries = 0;
    while board.keepouts.len() < want && tries < want * 200 {
        tries += 1;
        let w = rng.range(2, 8);
        let h = rng.range(2, 8);
        let x0 = rng.range(2, g.side - 3 - w);
        let y0 = rng.range(2, g.side - 3 - h);
        if x0 < 2 || y0 < 2 {
            continue;
        }
        let from = rng.below(g.layers as u64) as u8;
        let to = (from + rng.below(3) as u8).min(g.layers - 1);
        let m = ((1u32 << (to + 1)) - 1) & !((1u32 << from) - 1);
        let kind = if rng.chance(1, 3) { KeepoutKind::NoVia } else { KeepoutKind::NoCopper };
        let map = match kind {
            KeepoutKind::NoCopper => &g.occ,
            KeepoutKind::NoVia => &g.vias,
        };
        let clear = (y0..y0 + h).all(|y| (x0..x0 + w).all(|x| map[g.idx(x, y)] & m == 0));
        if !clear {
            continue;
        }
        let rect = Rect::new(x0 * PITCH, y0 * PITCH, (x0 + w) * PITCH, (y0 + h) * PITCH);
        board.keepouts.push(Keepout { rect, span: LayerSpan::new(from, to), kind });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tw_core::score;

    #[test]
    fn tiny_reference_passes() {
        for seed in 0..20 {
            let g = generate(&profile::TINY, seed).unwrap();
            assert_eq!(g.solved.connection_count(), profile::TINY.connections);
            let s = score::score(&g.solved);
            assert!(s.passed(), "seed {seed}: {:?}", s.drc.violations.first());
        }
    }

    #[test]
    fn small_reference_passes() {
        let g = generate(&profile::SMALL, 7).unwrap();
        let s = score::score(&g.solved);
        assert_eq!(s.connections_made, s.connections_total);
        assert!(s.drc.is_clean(), "{:?}", &s.drc.violations[..s.drc.violations.len().min(5)]);
        assert!(s.passed());
        assert!(!g.solved.groups.is_empty());
        assert!(!g.solved.keepouts.is_empty());
    }

    #[test]
    fn stripped_board_scores_zero() {
        let g = generate(&profile::SMALL, 3).unwrap();
        let s = score::score(&g.problem());
        assert_eq!(s.connections_made, 0);
        assert!(!s.passed());
    }

    #[test]
    fn deterministic() {
        let a = generate(&profile::SMALL, 42).unwrap();
        let b = generate(&profile::SMALL, 42).unwrap();
        assert_eq!(a.solved, b.solved);
    }
}
