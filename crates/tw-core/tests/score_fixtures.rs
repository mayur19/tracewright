//! Hand-worked scorer fixtures (SPEC §5). Lengths in nanometres.

use tw_core::board::*;
use tw_core::geom::{Pt, Rect};
use tw_core::score::{connectivity, score};

const MM: i64 = 1_000_000;

fn base() -> Board {
    Board {
        name: "fixture".into(),
        outline: Rect::new(0, 0, 10 * MM, 10 * MM),
        layers: 2,
        rules: Rules { via_diameter_min: 150_000, via_drill_min: 75_000, annular_min: 37_500, hole_clearance: 150_000, edge_clearance: 250_000 },
        classes: vec![NetClass { name: "signal".into(), width: 100_000, clearance: 100_000 }],
        nets: vec![Net { name: "A".into(), class: 0 }, Net { name: "B".into(), class: 0 }],
        pads: vec![],
        tracks: vec![],
        vias: vec![],
        keepouts: vec![],
        groups: vec![],
    }
}

fn smd(net: NetId, x: i64, y: i64, layer: u8) -> Pad {
    Pad { net, at: Pt::new(x, y), diameter: 150_000, drill: 0, span: LayerSpan::single(layer) }
}

fn tr(net: NetId, layer: u8, ax: i64, ay: i64, bx: i64, by: i64) -> Track {
    Track { net, layer, a: Pt::new(ax, ay), b: Pt::new(bx, by), width: 100_000 }
}

#[test]
fn track_touching_pad_edge_connects() {
    // Pad radius 75_000 at x = 4 mm; track half-width 50_000 ending at
    // 4 mm - 125_000 just touches it. One nanometre shorter does not.
    let mut b = base();
    b.pads = vec![smd(0, MM, MM, 0), smd(0, 4 * MM, MM, 0)];
    b.tracks = vec![tr(0, 0, MM, MM, 4 * MM - 125_000, MM)];
    let c = connectivity(&b);
    assert_eq!((c.total, c.made), (1, 1));
    b.tracks[0].b = Pt::new(4 * MM - 125_001, MM);
    let c = connectivity(&b);
    assert_eq!((c.total, c.made), (1, 0));
}

#[test]
fn via_joins_layers() {
    // Top pad -> layer 0 track -> via 0-1 -> layer 1 track -> bottom pad.
    let mut b = base();
    b.pads = vec![smd(0, MM, MM, 0), smd(0, 3 * MM, 3 * MM, 1)];
    b.tracks = vec![tr(0, 0, MM, MM, 3 * MM, MM), tr(0, 1, 3 * MM, MM, 3 * MM, 3 * MM)];
    assert_eq!(connectivity(&b).made, 0, "no via yet: the two layers are separate");
    b.vias = vec![Via { net: 0, at: Pt::new(3 * MM, MM), diameter: 150_000, drill: 75_000, span: LayerSpan::new(0, 1) }];
    let s = score(&b);
    assert_eq!((s.connections_total, s.connections_made), (1, 1));
    assert!(s.passed(), "{:?}", s.drc.violations);
}

#[test]
fn partial_three_pin_net() {
    // Net A has three pads; only two are joined: 1 of 2 connections.
    let mut b = base();
    b.pads = vec![smd(0, MM, MM, 0), smd(0, 3 * MM, MM, 0), smd(0, 6 * MM, MM, 0)];
    b.tracks = vec![tr(0, 0, MM, MM, 3 * MM, MM)];
    let c = connectivity(&b);
    assert_eq!((c.total, c.made, c.complete[0]), (2, 1, false));
}

#[test]
fn short_between_nets() {
    // A's track runs into B's pad: one island holds pads of two nets.
    let mut b = base();
    b.pads = vec![smd(0, MM, MM, 0), smd(1, 3 * MM, MM, 0)];
    b.tracks = vec![tr(0, 0, MM, MM, 3 * MM, MM)];
    let s = score(&b);
    assert_eq!(s.shorts, 1);
    assert!(!s.drc.is_clean());
    assert!(!s.passed());
}

#[test]
fn length_matched_group() {
    // A is 2.0 mm long, B is 2.1 mm: spread exactly 100_000 = tolerance, ok.
    // Lengthen B by 1 nm: spread 100_001, fail.
    let mut b = base();
    b.pads = vec![smd(0, MM, MM, 0), smd(0, 3 * MM, MM, 0), smd(1, MM, 3 * MM, 0), smd(1, 3_100_000, 3 * MM, 0)];
    b.tracks = vec![tr(0, 0, MM, MM, 3 * MM, MM), tr(1, 0, MM, 3 * MM, 3_100_000, 3 * MM)];
    b.groups = vec![MatchGroup { name: "G".into(), nets: vec![0, 1], tolerance: 100_000 }];
    let s = score(&b);
    assert_eq!(s.groups[0].spread, 100_000);
    assert!(s.passed(), "{:?}", s.drc.violations);
    b.pads[3].at = Pt::new(3_100_001, 3 * MM);
    b.tracks[1].b = Pt::new(3_100_001, 3 * MM);
    let s = score(&b);
    assert_eq!(s.groups[0].spread, 100_001);
    assert!(!s.passed());
}

#[test]
fn unrouted_group_member_fails() {
    // Both lengths are zero, so the spread is 0, but the nets are not
    // connected: the group fails.
    let mut b = base();
    b.pads = vec![smd(0, MM, MM, 0), smd(0, 3 * MM, MM, 0), smd(1, MM, 3 * MM, 0), smd(1, 3 * MM, 3 * MM, 0)];
    b.groups = vec![MatchGroup { name: "G".into(), nets: vec![0, 1], tolerance: 100_000 }];
    let s = score(&b);
    assert_eq!(s.groups[0].spread, 0);
    assert!(!s.groups[0].ok);
}
