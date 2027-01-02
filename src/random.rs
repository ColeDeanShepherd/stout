use std::collections::hash_map::RandomState;
use std::hash::{BuildHasher, Hasher};

use num_bigint::{BigInt, BigUint};

/// SplitMix64. Suitable for games, not for cryptography.
/// `new` seeds it from the standard library's per-process hashing keys.
pub(crate) struct Random(u64);

impl Random {
    pub(crate) fn seeded(seed: u64) -> Self {
        Random(seed)
    }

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
    pub(crate) fn between(&mut self, low: &BigInt, high: &BigInt) -> BigInt {
        let size = (high - low).magnitude() + 1u32;
        let bits = size.bits();
        // Rejecting values outside the range avoids favoring some of them.
        loop {
            let words = (0..bits.div_ceil(32)).map(|_| self.next() as u32).collect();
            let value = BigUint::new(words) >> (bits.div_ceil(32) * 32 - bits);
            if value < size {
                return low + BigInt::from(value);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{BigInt, Random};

    #[test]
    fn stays_within_inclusive_bounds() {
        let mut random = Random(1);
        let (low, high) = (BigInt::from(-1), BigInt::from(1));
        let mut seen = [false; 3];
        for _ in 0..100 {
            let value = random.between(&low, &high);
            let index = (-1..=1).position(|n| value == BigInt::from(n)).unwrap();
            seen[index] = true;
        }
        assert_eq!(seen, [true; 3]);
        assert_eq!(random.between(&high, &high), high);

        let high = BigInt::from(1) << 200;
        let low = -&high;
        for _ in 0..100 {
            let value = random.between(&low, &high);
            assert!(low <= value && value <= high);
        }
    }
}
