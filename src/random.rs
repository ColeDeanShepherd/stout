use std::collections::hash_map::RandomState;
use std::hash::{BuildHasher, Hasher};

/// SplitMix64, seeded from the standard library's per-process hashing keys.
/// Suitable for games, not for cryptography.
pub(crate) struct Random(u64);

impl Random {
    pub(crate) fn new() -> Self {
        Random(RandomState::new().build_hasher().finish())
    }

    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e3779b97f4a7c15);
        let mut value = self.0;
        value = (value ^ (value >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
        value = (value ^ (value >> 27)).wrapping_mul(0x94d049bb133111eb);
        value ^ (value >> 31)
    }

    /// Returns a value in `low..=high`; `low` must not exceed `high`.
    pub(crate) fn between(&mut self, low: i64, high: i64) -> i64 {
        let Some(size) = high.abs_diff(low).checked_add(1) else {
            return self.next() as i64;
        };
        // Rejecting the uneven tail avoids favoring some values.
        let limit = u64::MAX - u64::MAX % size;
        loop {
            let value = self.next();
            if value < limit {
                return low.wrapping_add((value % size) as i64);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Random;

    #[test]
    fn stays_within_inclusive_bounds() {
        let mut random = Random(1);
        let mut seen = [false; 3];
        for _ in 0..100 {
            let value = random.between(-1, 1);
            seen[(value + 1) as usize] = true;
        }
        assert_eq!(seen, [true; 3]);
        assert_eq!(random.between(7, 7), 7);
        random.between(i64::MIN, i64::MAX);
    }
}
