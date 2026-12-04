//! The scorer: decides whether a routed board passes. See SPEC §5.
//!
//! A board passes when
//! 1. every connection is made (each net's pads are joined by its copper),
//! 2. the design-rule checker reports nothing, and
//! 3. every length-matched group is within its tolerance.

use crate::board::Board;
use crate::drc::{self, Report};
use crate::geom::Cmp;
use crate::spatial::{build_grid, copper_of, ItemRef};

struct Dsu {
    p: Vec<u32>,
}

impl Dsu {
    fn new(n: usize) -> Dsu {
        Dsu { p: (0..n as u32).collect() }
    }
    fn find(&mut self, mut x: u32) -> u32 {
        while self.p[x as usize] != x {
            let g = self.p[self.p[x as usize] as usize];
            self.p[x as usize] = g;
            x = g;
        }
        x
    }
    fn union(&mut self, a: u32, b: u32) {
        let (a, b) = (self.find(a), self.find(b));
        if a != b {
            let (lo, hi) = if a < b { (a, b) } else { (b, a) };
            self.p[hi as usize] = lo;
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct GroupResult {
    pub name: String,
    /// Longest minus shortest routed length in the group, nanometres.
    pub spread: i64,
    pub tolerance: i64,
    pub ok: bool,
}

#[derive(Debug, Clone)]
pub struct Score {
    pub connections_total: usize,
    pub connections_made: usize,
    /// Copper islands that join pads of two or more different nets.
    pub shorts: usize,
    pub drc: Report,
    pub groups: Vec<GroupResult>,
}

impl Score {
    pub fn groups_ok(&self) -> usize {
        self.groups.iter().filter(|g| g.ok).count()
    }
    pub fn passed(&self) -> bool {
        self.connections_made == self.connections_total
            && self.shorts == 0
            && self.drc.is_clean()
            && self.groups.iter().all(|g| g.ok)
    }
}

#[derive(Debug, Clone)]
pub struct Connectivity {
    pub total: usize,
    pub made: usize,
    pub shorts: usize,
    /// Per net: are all of its pads joined?
    pub complete: Vec<bool>,
}

/// Connectivity only: how many connections are made, and how many shorts.
/// Two copper shapes are joined when they share a layer and touch or
/// overlap (edge gap <= 0).
pub fn connectivity(board: &Board) -> Connectivity {
    let copper = copper_of(board);
    let grid = build_grid(board, &copper, 0);
    let mut dsu = Dsu::new(copper.len());
    let mut stamp = vec![0u32; copper.len()];
    for (i, c) in copper.iter().enumerate() {
        let mark = i as u32 + 1;
        stamp[i] = mark;
        grid.neighbours(c, &mut stamp, mark, |j, _| {
            if (j as usize) > i && c.gap_within(&copper[j as usize], 0, Cmp::LessEq) {
                dsu.union(i as u32, j);
            }
        });
    }
    // Pads come first in `copper`, in pad order.
    let mut total = 0;
    let mut made = 0;
    let mut root_net: std::collections::HashMap<u32, u32> = std::collections::HashMap::new();
    let mut shorted: std::collections::HashSet<u32> = std::collections::HashSet::new();
    let mut complete = vec![false; board.nets.len()];
    for (net, pads) in board.pads_by_net().into_iter().enumerate() {
        if pads.is_empty() {
            complete[net] = true;
            continue;
        }
        total += pads.len() - 1;
        let mut roots: Vec<u32> = pads.iter().map(|&p| dsu.find(p as u32)).collect();
        roots.sort_unstable();
        roots.dedup();
        made += pads.len() - roots.len();
        complete[net] = roots.len() == 1;
    }
    for (i, c) in copper.iter().enumerate() {
        if let ItemRef::Pad(_) = c.item {
            let r = dsu.find(i as u32);
            match root_net.get(&r) {
                Some(&n) if n != c.net => {
                    shorted.insert(r);
                }
                Some(_) => {}
                None => {
                    root_net.insert(r, c.net);
                }
            }
        }
    }
    Connectivity { total, made, shorts: shorted.len(), complete }
}

/// Spread of each length-matched group. Lengths are summed per net in
/// floating point and rounded to the nearest nanometre before comparing.
/// A group with any net not fully connected fails, whatever its spread.
pub fn groups(board: &Board, complete: &[bool]) -> Vec<GroupResult> {
    let lengths = board.net_lengths();
    board
        .groups
        .iter()
        .map(|g| {
            let ls: Vec<i64> = g.nets.iter().map(|&n| lengths[n as usize].round() as i64).collect();
            let spread = match (ls.iter().max(), ls.iter().min()) {
                (Some(hi), Some(lo)) => hi - lo,
                _ => 0,
            };
            let routed = g.nets.iter().all(|&n| complete[n as usize]);
            GroupResult { name: g.name.clone(), spread, tolerance: g.tolerance, ok: routed && spread <= g.tolerance }
        })
        .collect()
}

/// Score a routed board.
pub fn score(board: &Board) -> Score {
    let c = connectivity(board);
    let groups = groups(board, &c.complete);
    Score { connections_total: c.total, connections_made: c.made, shorts: c.shorts, drc: drc::check(board), groups }
}
