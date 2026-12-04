//! The autorouter. See `docs/SPEC.md` §7.
//!
//! Nothing here routes yet. The pieces below are the planned shape of the
//! router; each returns `NotImplemented` naming the task that builds it.

use tw_core::board::{Board, NetId, Track, Via};
use tw_core::NotImplemented;

#[derive(Debug, Clone)]
pub struct RouteOptions {
    /// Worker threads. The budget machine has 4 cores.
    pub threads: usize,
    /// Give up after this many seconds and return the best partial result.
    pub time_limit_s: f64,
    /// Seed for any randomised choices, so runs are repeatable.
    pub seed: u64,
}

impl Default for RouteOptions {
    fn default() -> Self {
        RouteOptions { threads: 4, time_limit_s: 600.0, seed: 1 }
    }
}

#[derive(Debug, Clone, Default)]
pub struct RouteStats {
    pub passes: u32,
    pub ripups: u64,
    pub elapsed_s: f64,
}

#[derive(Debug, Clone)]
pub struct Routed {
    pub tracks: Vec<Track>,
    pub vias: Vec<Via>,
    /// Nets the router could not complete.
    pub unrouted: Vec<NetId>,
    pub stats: RouteStats,
}

impl Routed {
    /// The input board with this result's copper added.
    pub fn apply(&self, problem: &Board) -> Board {
        let mut b = problem.clone();
        b.tracks.extend_from_slice(&self.tracks);
        b.vias.extend_from_slice(&self.vias);
        b
    }
}

pub trait Router: Sync {
    fn name(&self) -> &'static str;
    fn route(&self, problem: &Board, opts: &RouteOptions) -> Result<Routed, NotImplemented>;
}

/// The planned router: a gridless search over a shape-based cost map,
/// with layer assignment, vias, negotiated rip-up and retry, and a final
/// length-tuning pass.
pub struct ShapeRouter;

impl Router for ShapeRouter {
    fn name(&self) -> &'static str {
        "shape"
    }

    fn route(&self, problem: &Board, opts: &RouteOptions) -> Result<Routed, NotImplemented> {
        let order = net_order(problem)?;
        let mut state = search::State::new(problem, opts)?;
        for net in order {
            search::route_net(&mut state, net)?;
        }
        vias::optimise(&mut state)?;
        ripup::negotiate(&mut state, opts)?;
        tune::match_lengths(&mut state)?;
        state.finish()
    }
}

/// Decide the order nets are routed in (short, constrained nets first).
pub fn net_order(_problem: &Board) -> Result<Vec<NetId>, NotImplemented> {
    Err(NotImplemented::new("TW-502", "net ordering"))
}

pub mod search {
    //! Path search for one net on the shape-based cost map.
    use super::*;

    pub struct State {
        _private: (),
    }

    impl State {
        pub fn new(_problem: &Board, _opts: &RouteOptions) -> Result<State, NotImplemented> {
            Err(NotImplemented::new("TW-501", "router search state and cost map"))
        }
        pub fn finish(self) -> Result<Routed, NotImplemented> {
            Err(NotImplemented::new("TW-509", "collect routed copper"))
        }
    }

    pub fn route_net(_s: &mut State, _net: NetId) -> Result<(), NotImplemented> {
        Err(NotImplemented::new("TW-503", "single-net path search"))
    }
}

pub mod vias {
    //! Layer assignment and via placement, including blind and buried vias.
    use super::*;

    pub fn optimise(_s: &mut search::State) -> Result<(), NotImplemented> {
        Err(NotImplemented::new("TW-601", "via placement and layer assignment"))
    }
}

pub mod ripup {
    //! Negotiated rip-up and retry: nets share congested space at a rising
    //! cost until no two nets want the same copper.
    use super::*;

    pub fn negotiate(_s: &mut search::State, _opts: &RouteOptions) -> Result<(), NotImplemented> {
        Err(NotImplemented::new("TW-701", "negotiated rip-up and retry"))
    }
}

pub mod tune {
    //! Length matching: add meanders to short members of each group until
    //! the group is within tolerance, without breaking any rule.
    use super::*;

    pub fn match_lengths(_s: &mut search::State) -> Result<(), NotImplemented> {
        Err(NotImplemented::new("TW-801", "length matching"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn router_is_a_stub_for_now() {
        let b = Board {
            name: "empty".into(),
            outline: tw_core::geom::Rect::new(0, 0, 1_000_000, 1_000_000),
            layers: 2,
            rules: tw_core::Rules { via_diameter_min: 1, via_drill_min: 1, annular_min: 0, hole_clearance: 0, edge_clearance: 0 },
            classes: vec![],
            nets: vec![],
            pads: vec![],
            tracks: vec![],
            vias: vec![],
            keepouts: vec![],
            groups: vec![],
        };
        let e = ShapeRouter.route(&b, &RouteOptions::default()).unwrap_err();
        assert_eq!(e.task, "TW-502");
    }
}
