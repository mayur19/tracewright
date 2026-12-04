//! Hand-worked design-rule fixtures. Every expected answer below was
//! worked out on paper from SPEC §4; the arithmetic is in the comments.
//! All lengths are nanometres (1 mm = 1_000_000).
//!
//! Base board: 10 mm square, 2 layers.
//!   class 0 "signal": width 100_000, clearance 100_000
//!   class 1 "wide":   width 200_000, clearance 150_000
//!   nets: 0 = N1 (signal), 1 = N2 (signal), 2 = N3 (wide)
//!   rules: via >= 150_000 / drill >= 75_000, annular >= 37_500,
//!          hole gap >= 150_000, edge gap >= 250_000

use tw_core::board::*;
use tw_core::drc::{check, Rule};
use tw_core::geom::{Pt, Rect};
use tw_core::spatial::ItemRef;

const MM: i64 = 1_000_000;

fn base(layers: u8) -> Board {
    Board {
        name: "fixture".into(),
        outline: Rect::new(0, 0, 10 * MM, 10 * MM),
        layers,
        rules: Rules { via_diameter_min: 150_000, via_drill_min: 75_000, annular_min: 37_500, hole_clearance: 150_000, edge_clearance: 250_000 },
        classes: vec![
            NetClass { name: "signal".into(), width: 100_000, clearance: 100_000 },
            NetClass { name: "wide".into(), width: 200_000, clearance: 150_000 },
        ],
        nets: vec![Net { name: "N1".into(), class: 0 }, Net { name: "N2".into(), class: 0 }, Net { name: "N3".into(), class: 1 }],
        pads: vec![],
        tracks: vec![],
        vias: vec![],
        keepouts: vec![],
        groups: vec![],
    }
}

fn tr(net: NetId, layer: u8, ax: i64, ay: i64, bx: i64, by: i64, w: i64) -> Track {
    Track { net, layer, a: Pt::new(ax, ay), b: Pt::new(bx, by), width: w }
}

fn via(net: NetId, x: i64, y: i64, d: i64, drill: i64, from: u8, to: u8) -> Via {
    Via { net, at: Pt::new(x, y), diameter: d, drill, span: LayerSpan::new(from, to) }
}

fn pad(net: NetId, x: i64, y: i64, d: i64, drill: i64, from: u8, to: u8) -> Pad {
    Pad { net, at: Pt::new(x, y), diameter: d, drill, span: LayerSpan::new(from, to) }
}

/// (rule, first item, second item) for every violation, in report order.
fn got(b: &Board) -> Vec<(Rule, ItemRef, Option<ItemRef>)> {
    check(b).violations.iter().map(|v| (v.rule, v.a, v.b)).collect()
}

use ItemRef::{Pad as P, Track as T, Via as V};

#[test]
fn parallel_tracks_exactly_at_clearance_pass() {
    // Centres 200_000 apart, half-widths 50_000 each: gap 100_000 = clearance.
    let mut b = base(2);
    b.tracks = vec![tr(0, 0, MM, MM, 3 * MM, MM, 100_000), tr(1, 0, MM, MM + 200_000, 3 * MM, MM + 200_000, 100_000)];
    assert_eq!(got(&b), vec![]);
}

#[test]
fn parallel_tracks_one_nm_too_close_fail() {
    // Gap 199_999 - 100_000 = 99_999 < 100_000.
    let mut b = base(2);
    b.tracks = vec![tr(0, 0, MM, MM, 3 * MM, MM, 100_000), tr(1, 0, MM, MM + 199_999, 3 * MM, MM + 199_999, 100_000)];
    assert_eq!(got(&b), vec![(Rule::Clearance, T(0), Some(T(1)))]);
}

#[test]
fn tracks_on_different_layers_do_not_interact() {
    let mut b = base(2);
    b.tracks = vec![tr(0, 0, MM, MM, 3 * MM, MM, 100_000), tr(1, 1, MM, MM, 3 * MM, MM, 100_000)];
    assert_eq!(got(&b), vec![]);
}

#[test]
fn same_net_overlap_is_fine() {
    let mut b = base(2);
    b.tracks = vec![tr(0, 0, MM, MM, 3 * MM, MM, 100_000), tr(0, 0, 2 * MM, MM, 2 * MM, 3 * MM, 100_000)];
    assert_eq!(got(&b), vec![]);
}

#[test]
fn larger_class_clearance_applies() {
    // N1 (signal, 100_000) next to N3 (wide, 150_000): use 150_000.
    // Half-widths 50_000 + 100_000. Centres 300_000 apart: gap 150_000, pass.
    let mut b = base(2);
    b.tracks = vec![tr(0, 0, MM, MM, 3 * MM, MM, 100_000), tr(2, 0, MM, MM + 300_000, 3 * MM, MM + 300_000, 200_000)];
    assert_eq!(got(&b), vec![]);
    // 299_999 apart: gap 149_999, fail.
    b.tracks[1] = tr(2, 0, MM, MM + 299_999, 3 * MM, MM + 299_999, 200_000);
    assert_eq!(got(&b), vec![(Rule::Clearance, T(0), Some(T(1)))]);
}

#[test]
fn diagonal_track_to_pad() {
    // Track along y = x from (1,1) mm to (3,3) mm. Pad centre offset from
    // (2,2) mm by (+d, -d), perpendicular to the track: distance d*sqrt(2).
    // Needed: 100_000 + 50_000 + 75_000 = 225_000, so d >= 159_099.0...
    // d = 159_100 -> 225_002.03, pass.  d = 159_099 -> 224_999.20, fail.
    let mut b = base(2);
    b.tracks = vec![tr(0, 0, MM, MM, 3 * MM, 3 * MM, 100_000)];
    b.pads = vec![pad(1, 2 * MM + 159_100, 2 * MM - 159_100, 150_000, 0, 0, 0)];
    assert_eq!(got(&b), vec![]);
    b.pads[0] = pad(1, 2 * MM + 159_099, 2 * MM - 159_099, 150_000, 0, 0, 0);
    assert_eq!(got(&b), vec![(Rule::Clearance, P(0), Some(T(0)))]);
}

#[test]
fn pad_beyond_track_end() {
    // Track (1,1)-(2,1) mm. Pad 225_000 straight past the end: exactly at
    // the limit, pass. 3-4-5 offset (135_000, 180_000) is also 225_000: pass.
    // 224_999 past the end: fail.
    let mut b = base(2);
    b.tracks = vec![tr(0, 0, MM, MM, 2 * MM, MM, 100_000)];
    b.pads = vec![pad(1, 2 * MM + 225_000, MM, 150_000, 0, 0, 0), pad(1, 2 * MM + 135_000, MM + 180_000, 150_000, 0, 0, 0)];
    assert_eq!(got(&b), vec![]);
    b.pads[0].at = Pt::new(2 * MM + 224_999, MM);
    assert_eq!(got(&b), vec![(Rule::Clearance, P(0), Some(T(0)))]);
}

#[test]
fn crossing_tracks_of_different_nets() {
    let mut b = base(2);
    b.tracks = vec![tr(0, 0, MM, 2 * MM, 3 * MM, 2 * MM, 100_000), tr(1, 0, 2 * MM, MM, 2 * MM, 3 * MM, 100_000)];
    assert_eq!(got(&b), vec![(Rule::Clearance, T(0), Some(T(1)))]);
}

#[test]
fn track_narrower_than_its_class() {
    // N3 is class "wide": minimum width 200_000.
    let mut b = base(2);
    b.tracks = vec![tr(2, 0, MM, MM, 3 * MM, MM, 150_000), tr(2, 1, MM, MM, 3 * MM, MM, 200_000)];
    assert_eq!(got(&b), vec![(Rule::TrackWidth, T(0), None)]);
}

#[test]
fn via_sizes_and_rings() {
    // V0: diameter 140_000 < 150_000 -> via-size. Ring (140-75)/2 = 32_500 -> annular too.
    // V1: drill 70_000 < 75_000 -> via-size. Ring (150-70)/2 = 40_000, fine.
    // V2: drill 80_000: ring (150-80)/2 = 35_000 < 37_500 -> annular only.
    // V3: 150_000 / 75_000: ring exactly 37_500, fine.
    // All the same net and 2 mm apart, so no clearance or hole rules fire.
    let mut b = base(2);
    b.vias = vec![
        via(0, 2 * MM, 2 * MM, 140_000, 75_000, 0, 1),
        via(0, 4 * MM, 2 * MM, 150_000, 70_000, 0, 1),
        via(0, 6 * MM, 2 * MM, 150_000, 80_000, 0, 1),
        via(0, 8 * MM, 2 * MM, 150_000, 75_000, 0, 1),
    ];
    assert_eq!(
        got(&b),
        vec![(Rule::ViaSize, V(0), None), (Rule::ViaSize, V(1), None), (Rule::AnnularRing, V(0), None), (Rule::AnnularRing, V(2), None)]
    );
}

#[test]
fn plated_pad_ring() {
    // Through pad 150_000 / 80_000: ring 35_000 < 37_500. Surface pads have no hole.
    let mut b = base(2);
    b.pads = vec![pad(0, 2 * MM, 2 * MM, 150_000, 80_000, 0, 1), pad(0, 5 * MM, 2 * MM, 100_000, 0, 0, 0)];
    assert_eq!(got(&b), vec![(Rule::AnnularRing, P(0), None)]);
}

#[test]
fn hole_to_hole() {
    // Same net (copper clearance does not apply). Drill radius 37_500 each.
    // Centres 225_000 apart: hole gap 150_000, pass. 224_999: fail.
    let mut b = base(2);
    b.vias = vec![via(0, 2 * MM, 2 * MM, 150_000, 75_000, 0, 1), via(0, 2 * MM + 225_000, 2 * MM, 150_000, 75_000, 0, 1)];
    assert_eq!(got(&b), vec![]);
    b.vias[1].at = Pt::new(2 * MM + 224_999, 2 * MM);
    assert_eq!(got(&b), vec![(Rule::HoleClearance, V(0), Some(V(1)))]);
}

#[test]
fn stacked_buried_vias_in_separate_spans() {
    // 4 layers. N1 via on 0-1 and N2 via on 2-3 at the same spot: no shared
    // layer, no shared lamination, so nothing fires.
    let mut b = base(4);
    b.vias = vec![via(0, 3 * MM, 3 * MM, 150_000, 75_000, 0, 1), via(1, 3 * MM, 3 * MM, 150_000, 75_000, 2, 3)];
    assert_eq!(got(&b), vec![]);
    // Spans 0-1 and 1-2 share layer 1: copper overlaps there and the holes collide.
    b.vias[1].span = LayerSpan::new(1, 2);
    assert_eq!(got(&b), vec![(Rule::Clearance, V(0), Some(V(1))), (Rule::HoleClearance, V(0), Some(V(1)))]);
}

#[test]
fn edge_clearance() {
    // Track half-width 50_000 with its end at x = 300_000: copper reaches
    // 250_000 = edge clearance, pass. At 299_999: fail.
    let mut b = base(2);
    b.tracks = vec![tr(0, 0, 300_000, MM, 2 * MM, MM, 100_000)];
    assert_eq!(got(&b), vec![]);
    b.tracks[0].a = Pt::new(299_999, MM);
    assert_eq!(got(&b), vec![(Rule::EdgeClearance, T(0), None)]);
    // Pad radius 75_000 at y = 10 mm - 324_999 reaches 249_999 from the top edge.
    b.tracks.clear();
    b.pads = vec![pad(0, 5 * MM, 10 * MM - 324_999, 150_000, 0, 0, 0)];
    assert_eq!(got(&b), vec![(Rule::EdgeClearance, P(0), None)]);
}

#[test]
fn no_copper_keepout() {
    // Keep-out (4,4)-(5,5) mm on layer 0. A track whose edge just touches
    // the bottom side (centre at 4 mm - 50_000) passes; one nanometre
    // closer fails. The same track on layer 1 passes.
    let mut b = base(2);
    b.keepouts = vec![Keepout { rect: Rect::new(4 * MM, 4 * MM, 5 * MM, 5 * MM), span: LayerSpan::single(0), kind: KeepoutKind::NoCopper }];
    b.tracks = vec![tr(0, 0, 3 * MM, 4 * MM - 50_000, 6 * MM, 4 * MM - 50_000, 100_000)];
    assert_eq!(got(&b), vec![]);
    b.tracks[0] = tr(0, 0, 3 * MM, 4 * MM - 49_999, 6 * MM, 4 * MM - 49_999, 100_000);
    assert_eq!(got(&b), vec![(Rule::Keepout, T(0), None)]);
    b.tracks[0].layer = 1;
    assert_eq!(got(&b), vec![]);
}

#[test]
fn no_via_keepout() {
    // Tracks may cross a no-via area; vias may not overlap it. A via whose
    // edge touches the side (centre 75_000 outside) is fine.
    let mut b = base(2);
    b.keepouts = vec![Keepout { rect: Rect::new(4 * MM, 4 * MM, 5 * MM, 5 * MM), span: LayerSpan::new(0, 1), kind: KeepoutKind::NoVia }];
    b.tracks = vec![tr(0, 0, 3 * MM, 4_500_000, 6 * MM, 4_500_000, 100_000)];
    b.vias = vec![via(1, 4 * MM - 75_000, 2 * MM, 150_000, 75_000, 0, 1)];
    assert_eq!(got(&b), vec![]);
    b.vias[0].at = Pt::new(4_500_000, 4_800_000);
    assert_eq!(got(&b), vec![(Rule::Keepout, V(0), None)]);
}

#[test]
fn layer_out_of_range_stops_the_check() {
    // Layer 2 on a 2-layer board. The narrow width would also be wrong,
    // but the check stops at the broken reference.
    let mut b = base(2);
    b.tracks = vec![tr(2, 2, MM, MM, 2 * MM, MM, 10)];
    assert_eq!(got(&b), vec![(Rule::LayerRange, T(0), None)]);
}

#[test]
fn unknown_net() {
    let mut b = base(2);
    b.tracks = vec![tr(99, 0, MM, MM, 2 * MM, MM, 100_000)];
    assert_eq!(got(&b), vec![(Rule::BadReference, T(0), None)]);
}

#[test]
fn pad_to_pad() {
    // Surface pads radius 75_000: centres 250_000 apart give gap 100_000, pass;
    // 225_000 apart give 75_000, fail. The through pad joins on layer 0 too.
    let mut b = base(2);
    b.pads = vec![pad(0, 2 * MM, 2 * MM, 150_000, 0, 0, 0), pad(1, 2 * MM + 250_000, 2 * MM, 150_000, 0, 0, 0)];
    assert_eq!(got(&b), vec![]);
    b.pads[1].at = Pt::new(2 * MM + 225_000, 2 * MM);
    assert_eq!(got(&b), vec![(Rule::Clearance, P(0), Some(P(1)))]);
    // A bottom-side surface pad at the same spot does not touch a top one.
    b.pads[1] = pad(1, 2 * MM, 2 * MM, 150_000, 0, 1, 1);
    assert_eq!(got(&b), vec![]);
}

#[test]
fn report_is_sorted_and_stable() {
    // Three problems; the report orders them by rule, then by item.
    let mut b = base(2);
    b.tracks = vec![
        tr(2, 0, MM, 5 * MM, 3 * MM, 5 * MM, 100_000),           // too narrow for "wide"
        tr(0, 0, MM, MM, 3 * MM, MM, 100_000),
        tr(1, 0, MM, MM + 150_000, 3 * MM, MM + 150_000, 100_000), // 50_000 gap to T1
    ];
    b.vias = vec![via(0, 8 * MM, 8 * MM, 100_000, 75_000, 0, 1)]; // too small, thin ring
    let first = got(&b);
    assert_eq!(
        first,
        vec![
            (Rule::Clearance, T(1), Some(T(2))),
            (Rule::TrackWidth, T(0), None),
            (Rule::ViaSize, V(0), None),
            (Rule::AnnularRing, V(0), None),
        ]
    );
    assert_eq!(first, got(&b));
}
