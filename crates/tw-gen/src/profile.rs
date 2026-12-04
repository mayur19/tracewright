//! Board size profiles and the fixed 1,000-board suite.

use crate::rng::mix;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Profile {
    pub name: &'static str,
    pub layers: u8,
    pub connections: usize,
}

pub const TINY: Profile = Profile { name: "tiny", layers: 2, connections: 24 };
pub const SMALL: Profile = Profile { name: "small", layers: 4, connections: 400 };
pub const MEDIUM: Profile = Profile { name: "medium", layers: 8, connections: 2_000 };
pub const LARGE: Profile = Profile { name: "large", layers: 14, connections: 5_000 };
/// The budget board: 20 layers, 10,000 connections.
pub const FULL: Profile = Profile { name: "full", layers: 20, connections: 10_000 };

pub fn by_name(name: &str) -> Option<Profile> {
    [TINY, SMALL, MEDIUM, LARGE, FULL].into_iter().find(|p| p.name == name)
}

/// Seed of the standard suite. Changing it changes every board.
pub const SUITE_SEED: u64 = 0x7472_6163_6577_7269;

/// Number of boards in the standard suite.
pub const SUITE_SIZE: usize = 1_000;

/// The profile and seed of board `i` of the standard suite.
///
/// Mix (worked out from the seeds and pinned by `suite_mix`): 300 boards
/// on 2 layers, 380 on 4, 200 on 6 to 10, 100 on 12 to 16 and 20
/// full-size boards (every 50th), 1,165,678 connections in all.
pub fn suite_board(i: usize) -> (Profile, u64) {
    let seed = mix(SUITE_SEED, i as u64);
    let r = (seed >> 11) % 1000;
    if i % 50 == 0 {
        return (FULL, seed);
    }
    let p = match i % 49 {
        0..=14 => Profile { name: "suite-2l", layers: 2, connections: 20 + (r as usize % 100) },
        15..=33 => Profile { name: "suite-4l", layers: 4, connections: 150 + (r as usize % 500) },
        34..=43 => Profile { name: "suite-8l", layers: 6 + 2 * (r as u8 % 3), connections: 1_200 + (r as usize % 2_000) },
        _ => Profile { name: "suite-14l", layers: 12 + 2 * (r as u8 % 3), connections: 4_000 + (r as usize % 3_000) },
    };
    (p, seed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn suite_mix() {
        let mut full = 0;
        let mut by_layers = std::collections::BTreeMap::new();
        for i in 0..SUITE_SIZE {
            let (p, _) = suite_board(i);
            if p == FULL {
                full += 1;
            }
            *by_layers.entry(p.layers).or_insert(0) += 1;
        }
        assert_eq!(full, 20);
        let get = |l: u8| *by_layers.get(&l).unwrap_or(&0);
        assert_eq!(get(2), 300);
        assert_eq!(get(4), 380);
        assert_eq!(get(6) + get(8) + get(10), 200);
        assert_eq!(get(12) + get(14) + get(16), 100);
        let conns: usize = (0..SUITE_SIZE).map(|i| suite_board(i).0.connections).sum();
        assert_eq!(conns, 1_165_678);
    }
}
