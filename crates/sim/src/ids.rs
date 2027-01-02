//! One rule for ids: an id is given once, never reused, and never a row number.
//! Rows move when something is removed, so look them up through an `IdMap`.
//! Road ids are still plain `u32` and have their own maps in `roads/`.

use std::collections::HashMap;
use std::hash::Hash;

use crate::random::stable_random;

macro_rules! id_type {
    ($(#[$doc:meta])* $name:ident) => {
        $(#[$doc])*
        #[derive(
            Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, serde::Serialize, serde::Deserialize,
        )]
        #[repr(transparent)]
        #[serde(transparent)]
        pub struct $name(pub u32);

        impl std::fmt::Display for $name {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                self.0.fmt(f)
            }
        }
    };
}

id_type!(
    /// A citizen, alive or dead.
    CitizenId
);
id_type!(HouseholdId);

/// What a public code stands for. The values are part of every code: never change them.
/// 3 to 7 are reserved for road node, road segment, lot, building and vehicle.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum IdKind {
    Citizen = 1,
    Household = 2,
}

/// Row of each id. It cannot be iterated: hash order would make runs differ.
/// Not saved; `Sim::rebuild_id_maps` makes it again on load.
#[derive(Clone, Debug)]
pub struct IdMap<K>(HashMap<K, u32>);

impl<K> Default for IdMap<K> {
    fn default() -> Self {
        Self(HashMap::new())
    }
}

impl<K: Copy + Eq + Hash> IdMap<K> {
    /// Where an id is listed twice, its first row counts.
    pub fn from_rows(ids: &[K]) -> Self {
        let mut map = HashMap::with_capacity(ids.len());
        for (row, &id) in ids.iter().enumerate() {
            map.entry(id).or_insert(row as u32);
        }
        Self(map)
    }
    pub fn get(&self, id: K) -> Option<usize> {
        self.0.get(&id).map(|&row| row as usize)
    }
    pub fn set(&mut self, id: K, row: usize) {
        self.0.insert(id, row as u32);
    }
    pub fn remove(&mut self, id: K) {
        self.0.remove(&id);
    }
    pub fn len(&self) -> usize {
        self.0.len()
    }
}

const CODE_BITS: u32 = 50;
const CODE_LEN: usize = 10;
const CODE_MASK: u64 = (1 << CODE_BITS) - 1;
const KIND_SHIFT: u32 = 40;
const EVENT_ID_KEY: u64 = 100;
const CROCKFORD: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";

/// The code players see: 10 Crockford characters, unique per kind and id in one world.
pub fn public_code(kind: IdKind, id: u32, seed: u64) -> String {
    // Multiplying by an odd number modulo 2^50 never maps two inputs to one code.
    let odd_key = (stable_random(0, EVENT_ID_KEY, seed) | 1) & CODE_MASK;
    let packed = ((kind as u64) << KIND_SHIFT) | id as u64;
    let code = packed.wrapping_mul(odd_key) & CODE_MASK;
    (0..CODE_LEN)
        .rev()
        .map(|i| CROCKFORD[(code >> (5 * i)) as usize & 31] as char)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn codes_are_unique_and_differ_by_kind() {
        let mut seen = HashSet::new();
        for id in 0..1_000_000 {
            let code = public_code(IdKind::Citizen, id, 7);
            assert_eq!(code.len(), CODE_LEN);
            assert!(seen.insert(code), "code of {id} is used twice");
        }
        for id in (0..1_000_000).step_by(37) {
            assert!(!seen.contains(&public_code(IdKind::Household, id, 7)));
        }
        assert_ne!(public_code(IdKind::Citizen, 1, 7), public_code(IdKind::Citizen, 1, 8));
    }

    #[test]
    fn ids_are_saved_as_plain_numbers() {
        assert_eq!(serde_json::to_string(&[CitizenId(4), CitizenId(9)]).unwrap(), "[4,9]");
        assert_eq!(serde_json::from_str::<HouseholdId>("12").unwrap(), HouseholdId(12));
    }
}
