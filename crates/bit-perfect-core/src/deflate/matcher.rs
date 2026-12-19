// SPDX-License-Identifier: Apache-2.0

//! Search of earlier occurrences of the bytes at a position.
//!
//! Positions are stored as `position + WINDOW`, so in a table full of zeros
//! every entry is already too far.

use super::symbols::{MAX_MATCH, MIN_MATCH, Token};

/// Size of the tables of links between positions.
pub const WINDOW: usize = 32768;
/// The entry of a position is replaced when the distance reaches `WINDOW`, so
/// the longest distance of the format is not used.
const MAX_DISTANCE: u32 = 32767;
/// Beyond this, three literals usually cost less than a match.
const MAX_DISTANCE_3: u32 = 4096;

const HASH3_BITS: u32 = 14;
const HASH4_BITS: u32 = 16;

/// Bytes read by the hashes.
const HASHED: usize = 4;

#[inline]
fn hashes(data: &[u8], position: usize) -> (usize, usize) {
    let b = &data[position..position + HASHED];
    let word = u32::from_le_bytes([b[0], b[1], b[2], b[3]]);
    let hash3 = (word << 8_u32).wrapping_mul(0x9e37_79b1) >> (32 - HASH3_BITS);
    let hash4 = word.wrapping_mul(0x9e37_79b1) >> (32 - HASH4_BITS);
    (hash3 as usize, hash4 as usize)
}

#[inline]
fn stored(position: usize) -> u32 {
    u32::try_from(position + WINDOW).expect("a segment is far smaller than 4 GiB")
}

/// How many bytes from `a` and from `b` are equal, at most `limit`. `a` comes
/// before `b`, and `limit` bytes follow `b`.
#[inline]
fn common_length(data: &[u8], a: usize, b: usize, limit: u32) -> u32 {
    let (x, y) = (&data[a..], &data[b..b + limit as usize]);
    let mut length = 0_u32;
    for (p, q) in x.chunks_exact(8).zip(y.chunks_exact(8)) {
        let p = u64::from_le_bytes([p[0], p[1], p[2], p[3], p[4], p[5], p[6], p[7]]);
        let q = u64::from_le_bytes([q[0], q[1], q[2], q[3], q[4], q[5], q[6], q[7]]);
        if p != q {
            return length + (p ^ q).trailing_zeros() / 8;
        }
        length += 8;
    }
    while length < limit && x[length as usize] == y[length as usize] {
        length += 1;
    }
    length
}

/// The longest match possible at `position`.
#[inline]
fn limit_at(data: &[u8], position: usize) -> u32 {
    u32::try_from(data.len() - position).map_or(MAX_MATCH, |left| left.min(MAX_MATCH))
}

/// Finds the longest match through lists of positions with the same hash.
pub struct ChainMatcher {
    head3: Vec<u32>,
    head4: Vec<u32>,
    previous: Vec<u32>,
}

impl ChainMatcher {
    pub fn new() -> Self {
        Self {
            head3: vec![0; 1 << HASH3_BITS],
            head4: vec![0; 1 << HASH4_BITS],
            previous: vec![0; WINDOW],
        }
    }

    /// Adds a position. They must be added in order, without gaps.
    #[inline]
    pub fn insert(&mut self, data: &[u8], position: usize) {
        if data.len() - position < HASHED {
            return;
        }
        let (hash3, hash4) = hashes(data, position);
        let current = stored(position);
        self.head3[hash3] = current;
        self.previous[position % WINDOW] = self.head4[hash4];
        self.head4[hash4] = current;
    }

    /// Adds `position` and returns the longest match there that is longer than
    /// `longer_than`, as length and distance. Among equal lengths, the
    /// nearest.
    pub fn insert_and_find(
        &mut self,
        data: &[u8],
        position: usize,
        longer_than: u32,
        depth: u32,
        nice: u32,
    ) -> Option<(u32, u32)> {
        let limit = limit_at(data, position);
        if (limit as usize) < HASHED {
            return None;
        }
        let (hash3, hash4) = hashes(data, position);
        let current = stored(position);
        let near = self.head3[hash3];
        let mut candidate = self.head4[hash4];
        self.head3[hash3] = current;
        self.previous[position % WINDOW] = candidate;
        self.head4[hash4] = current;

        let mut best = None;
        let mut best_length = longer_than;
        if best_length < MIN_MATCH && current - near <= MAX_DISTANCE_3 {
            let distance = current - near;
            let start = position - distance as usize;
            if data[start..start + 3] == data[position..position + 3] {
                best = Some((MIN_MATCH, distance));
                best_length = MIN_MATCH;
            }
        }
        for _ in 0..depth {
            let distance = current - candidate;
            if distance > MAX_DISTANCE || best_length >= limit {
                break;
            }
            steps::add(1);
            let start = position - distance as usize;
            // The byte that would make it longer rules out most candidates.
            let last = best_length as usize;
            if data[start + last] == data[position + last] {
                let length = common_length(data, start, position, limit);
                if length > best_length && length > MIN_MATCH {
                    best = Some((length, distance));
                    best_length = length;
                    if length >= nice {
                        break;
                    }
                }
            }
            candidate = self.previous[start % WINDOW];
        }
        best
    }
}

/// Finds a match for every useful length, through binary trees of positions
/// sorted by the bytes that follow them.
pub struct TreeMatcher {
    head3: Vec<u32>,
    head4: Vec<u32>,
    /// For each position, the roots of the subtrees with smaller and with
    /// larger strings.
    children: Vec<[u32; 2]>,
}

impl TreeMatcher {
    pub fn new() -> Self {
        Self {
            head3: vec![0; 1 << HASH3_BITS],
            head4: vec![0; 1 << HASH4_BITS],
            children: vec![[0; 2]; WINDOW],
        }
    }

    /// Adds `position` and gives to `found` the matches there, each longer
    /// than the one before. Positions must be added in order, without gaps.
    pub fn insert_and_find(
        &mut self,
        data: &[u8],
        position: usize,
        depth: u32,
        nice: u32,
        mut found: impl FnMut(Token),
    ) {
        let limit = limit_at(data, position);
        if (limit as usize) < HASHED {
            return;
        }
        let nice = nice.min(limit);
        let (hash3, hash4) = hashes(data, position);
        let current = stored(position);
        let near = self.head3[hash3];
        let mut node = self.head4[hash4];
        self.head3[hash3] = current;
        self.head4[hash4] = current;

        let mut best_length = MIN_MATCH - 1;
        if current - near <= MAX_DISTANCE_3 {
            let distance = current - near;
            let start = position - distance as usize;
            if data[start..start + 3] == data[position..position + 3] {
                found(Token::new_match(MIN_MATCH, distance));
                best_length = MIN_MATCH;
            }
        }

        // The tree is rebuilt with the new position as root: the nodes on the
        // way down go to one side or the other. `slots` are the links to fill
        // next; `common`, how many bytes the last node of each side shares.
        let mut slots = [(position % WINDOW, 0_usize), (position % WINDOW, 1_usize)];
        let mut common = [0_u32; 2];
        for _ in 0..depth {
            let distance = current - node;
            if distance > MAX_DISTANCE {
                break;
            }
            steps::add(1);
            let start = position - distance as usize;
            let known = common[0].min(common[1]);
            let length = known
                + common_length(
                    data,
                    start + known as usize,
                    position + known as usize,
                    limit - known,
                );
            if length > best_length {
                best_length = length;
                found(Token::new_match(length, distance));
            }
            let children = self.children[start % WINDOW];
            if length >= nice {
                // Close enough to equal: it takes the place of the old node.
                for (slot, child) in slots.into_iter().zip(children) {
                    self.children[slot.0][slot.1] = child;
                }
                return;
            }
            let side =
                usize::from(data[start + length as usize] > data[position + length as usize]);
            self.children[slots[side].0][slots[side].1] = node;
            slots[side] = (start % WINDOW, 1 - side);
            common[side] = length;
            node = children[1 - side];
        }
        for slot in slots {
            self.children[slot.0][slot.1] = 0;
        }
    }
}

/// Counts the candidates compared, in the tests of this crate only.
pub mod steps {
    #[cfg(test)]
    std::thread_local! {
        static STEPS: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
    }

    #[cfg(test)]
    pub fn add(count: u64) {
        STEPS.set(STEPS.get() + count);
    }

    #[cfg(not(test))]
    #[inline(always)]
    pub fn add(_count: u64) {}

    /// The steps of this thread since the last call.
    #[cfg(test)]
    pub fn take() -> u64 {
        STEPS.take()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The longest match at `position` with the nearest distance, by trying
    /// all of them.
    fn longest(data: &[u8], position: usize) -> (u32, u32) {
        let limit = limit_at(data, position);
        let mut best = (0_u32, 0_u32);
        for distance in 1..=position.min(MAX_DISTANCE as usize) {
            let length = common_length(data, position - distance, position, limit);
            if length > best.0 {
                best = (length, u32::try_from(distance).unwrap());
            }
        }
        best
    }

    fn sample() -> Vec<u8> {
        // Few symbols, so that matches of many lengths exist.
        let mut state = 7_u32;
        (0..3000_usize)
            .map(|i| {
                state = state.wrapping_mul(0x0019_660d).wrapping_add(0x3c6e_f35f);
                if i % 700 > 600 {
                    9
                } else {
                    state.to_le_bytes()[3] % 3
                }
            })
            .collect()
    }

    #[test]
    fn unlimited_searches_find_the_longest_match() {
        let data = sample();
        let mut chain = ChainMatcher::new();
        let mut tree = TreeMatcher::new();
        for position in 0..data.len() {
            let expected = longest(&data, position);
            let from_chain = chain.insert_and_find(&data, position, 2, 5000, MAX_MATCH);
            let mut from_tree = Vec::new();
            tree.insert_and_find(&data, position, 5000, MAX_MATCH, |t| {
                from_tree.push(t.parts())
            });
            for &(length, distance) in from_tree.iter().chain(&from_chain) {
                let start = position - distance as usize;
                assert!(common_length(&data, start, position, length) == length);
            }
            assert!(from_tree.is_sorted_by(|a, b| a.0 < b.0));
            if expected.0 > MIN_MATCH && data.len() - position >= HASHED {
                assert_eq!(from_chain, Some(expected), "chain at {position}");
                let best = from_tree.last().map(|m| m.0);
                assert_eq!(best, Some(expected.0), "tree at {position}");
            }
        }
    }
}
