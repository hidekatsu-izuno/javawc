//! Bounded unsigned arithmetic for the scaled binary64 digit expansion.

use std::cmp::Ordering::{self, Equal, Less};

// After cancellation, the binary64 scales and their decimal digit expansions
// fit in 1,024 bits, including the extra word space for rounding comparisons.
const LIMBS: usize = 16;

#[derive(Clone, Copy)]
pub(super) struct Unsigned {
    words: [u64; LIMBS],
    len: usize,
}

impl Unsigned {
    pub(super) fn scaled(coefficient: u64, mut fives: u32, twos: u32) -> Self {
        let mut words = [0; LIMBS];
        let offset = (twos / 64) as usize;
        words[offset] = coefficient;
        let mut result = Self {
            words,
            len: offset + 1,
        };
        result.multiply(1 << (twos % 64));
        // 5^27 is the largest power of five that fits in a single word.
        while fives >= 27 {
            result.multiply(5_u64.pow(27));
            fives -= 27;
        }
        if fives > 0 {
            result.multiply(5_u64.pow(fives));
        }
        result
    }

    pub(super) fn multiply(&mut self, factor: u64) {
        let mut carry = 0;
        for word in &mut self.words[..self.len] {
            let product = u128::from(*word) * u128::from(factor) + carry;
            *word = product as u64;
            carry = product >> 64;
        }
        if carry != 0 {
            self.words[self.len] = carry as u64;
            self.len += 1;
        }
    }

    pub(super) fn add(&mut self, other: &Self) {
        self.len = self.len.max(other.len);
        let mut carry = 0;
        for (word, &extra) in self.words[..self.len].iter_mut().zip(&other.words) {
            let sum = u128::from(*word) + u128::from(extra) + carry;
            *word = sum as u64;
            carry = sum >> 64;
        }
        if carry != 0 {
            self.words[self.len] = carry as u64;
            self.len += 1;
        }
    }

    pub(super) fn compare(&self, other: &Self) -> Ordering {
        match self.len.cmp(&other.len) {
            Equal => self.words[..self.len]
                .iter()
                .rev()
                .cmp(other.words[..other.len].iter().rev()),
            difference => difference,
        }
    }

    fn subtract(&mut self, other: &Self) {
        let mut borrow = false;
        for (word, &extra) in self.words[..self.len].iter_mut().zip(&other.words) {
            let (difference, first_borrow) = word.overflowing_sub(extra);
            let (difference, second_borrow) = difference.overflowing_sub(u64::from(borrow));
            *word = difference;
            borrow = first_borrow || second_borrow;
        }
        debug_assert!(!borrow);
        while self.len != 0 && self.words[self.len - 1] == 0 {
            self.len -= 1;
        }
    }

    pub(super) fn decimal_step(&mut self, divisor: &Self) -> u8 {
        // At most nine subtractions are needed for one decimal digit.
        let mut digit = 0;
        while self.compare(divisor) != Less {
            self.subtract(divisor);
            digit += 1;
        }
        debug_assert!(digit <= 9);
        self.multiply(10);
        digit
    }
}
