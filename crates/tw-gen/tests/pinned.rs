//! Pinned generator output. If one of these changes, every stored result
//! and every published score changes with it: bump the generator version
//! in SPEC §6 and say so in the change log rather than updating the
//! numbers quietly.

use tw_core::fingerprint;
use tw_gen::{generate, profile};

#[test]
fn tiny_seed_1() {
    let g = generate(&profile::TINY, 1).unwrap();
    assert_eq!(format!("{:016x}", fingerprint::board(&g.problem())), "2a5cad68fc6f6c54");
    assert_eq!(format!("{:016x}", fingerprint::board(&g.solved)), "6050d53244fd525e");
}

#[test]
fn small_seed_42() {
    let g = generate(&profile::SMALL, 42).unwrap();
    assert_eq!(format!("{:016x}", fingerprint::board(&g.problem())), "1af50d018c8ee37a");
    assert_eq!(format!("{:016x}", fingerprint::board(&g.solved)), "efcd04d7aef393d2");
}

#[test]
fn full_seed_1_shape() {
    let g = generate(&profile::FULL, 1).unwrap();
    let b = &g.solved;
    assert_eq!(b.layers, 20);
    assert_eq!(b.connection_count(), 10_000);
    assert_eq!(b.pads.len(), 19_822);
    assert_eq!(format!("{:016x}", fingerprint::board(&g.problem())), "67d5d210292a0fda");
}
