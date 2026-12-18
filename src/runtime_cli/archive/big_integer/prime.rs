//! BigInteger randomness stays in the caller's Java Random. Each host step
//! consumes one virtual nextInt or nextBytes result and requests the next.
use super::*;
use std::sync::LazyLock;
use wasmtime::ensure;

const SIEVE_THRESHOLD: i32 = 95;
const SMALL_FACTORS: [u32; 12] = [3, 5, 7, 11, 13, 17, 19, 23, 29, 31, 37, 41];

static SIEVE_PRIMES: LazyLock<Vec<usize>> = LazyLock::new(|| {
    let mut marked = vec![false; 2 * 150 * 64];
    let mut primes = Vec::new();
    for n in (3..marked.len()).step_by(2) {
        if !marked[n] {
            primes.push(n);
            for multiple in (n * n..marked.len()).step_by(2 * n) {
                marked[multiple] = true;
            }
        }
    }
    primes
});

struct Sieve {
    base: BigNum,
    marked: Vec<bool>,
    cursor: usize,
}

impl Sieve {
    fn new(mut base: BigNum, bits: i32) -> Result<Self> {
        base.clear_bit(0)?;
        let mut marked = vec![false; (bits as usize / 20) * 64];
        for &prime in SIEVE_PRIMES.iter() {
            let mut offset = prime - base.mod_word(prime as _)? as usize;
            if offset % 2 == 0 {
                offset += prime;
            }
            for index in (offset / 2..marked.len()).step_by(prime) {
                marked[index] = true;
            }
        }
        Ok(Self {
            base,
            marked,
            cursor: 0,
        })
    }

    fn next(&mut self, bits: i32) -> Result<Option<BigNum>> {
        loop {
            while self.cursor < self.marked.len() {
                let index = self.cursor;
                self.cursor += 1;
                if !self.marked[index] {
                    let mut candidate = self.base.to_owned()?;
                    candidate.add_word((index * 2 + 1) as _)?;
                    return Ok(Some(candidate));
                }
            }
            self.base.add_word((2 * self.marked.len()) as _)?;
            if self.base.num_bits() != bits {
                return Ok(None);
            }
            *self = Self::new(self.base.to_owned()?, bits)?;
        }
    }
}

struct Trial {
    candidate: BigNum,
    minus_one: BigNum,
    odd: BigNum,
    shifts: i32,
    remaining: i32,
    context: BigNumContext,
}

impl Trial {
    fn new(candidate: BigNum, certainty: i32) -> Result<Self> {
        let max = match candidate.num_bits() {
            ..100 => 50,
            ..256 => 27,
            ..512 => 15,
            ..768 => 8,
            ..1024 => 4,
            _ => 2,
        };
        let mut minus_one = candidate.to_owned()?;
        minus_one.sub_word(1)?;
        let mut shifts = 0;
        while !minus_one.is_bit_set(shifts) {
            shifts += 1;
        }
        let mut odd = BigNum::new()?;
        odd.rshift(&minus_one, shifts)?;
        Ok(Self {
            candidate,
            minus_one,
            odd,
            shifts,
            remaining: ((certainty.saturating_add(1)) / 2).clamp(0, max),
            context: BigNumContext::new()?,
        })
    }

    fn accepts(&mut self, base: &BigNumRef) -> Result<bool> {
        if base.num_bits() <= 1 || base >= &*self.candidate {
            return Ok(true); // rejection sampling, no round consumed
        }
        self.remaining -= 1;
        let mut z = BigNum::new()?;
        z.mod_exp(base, &self.odd, &self.candidate, &mut self.context)?;
        if z.num_bits() == 1 || z == self.minus_one {
            return Ok(true);
        }
        let mut square = BigNum::new()?;
        for _ in 1..self.shifts {
            square.mod_sqr(&z, &self.candidate, &mut self.context)?;
            if square == self.minus_one {
                return Ok(true);
            }
            if square.num_bits() == 1 {
                break;
            }
            std::mem::swap(&mut z, &mut square);
        }
        Ok(false)
    }
}

struct Generation {
    bits: i32,
    certainty: i32,
    prime: bool,
    words: Vec<u8>,
    sieve: Option<Sieve>,
    trial: Option<Trial>,
}

fn magnitude(mut bytes: Vec<u8>, bits: i32) -> Result<BigNum> {
    ensure!(
        bytes.len() == (bits as usize).div_ceil(8),
        "wrong random byte count"
    );
    if let Some(first) = bytes.first_mut() {
        *first &= 0xff >> ((8 - bits % 8) % 8);
    }
    Ok(BigNum::from_slice(&bytes)?)
}

impl Generation {
    fn request(&self) -> i32 {
        if let Some(trial) = &self.trial {
            (trial.candidate.num_bits() + 7) / 8
        } else if self.prime && self.bits < SIEVE_THRESHOLD {
            op::RANDOM_WORD
        } else {
            ((self.bits as u32 + 7) / 8) as i32
        }
    }

    fn advance(&mut self, word: i32, bytes: Vec<u8>) -> Result<Option<BigNum>> {
        let mut small = None;
        if !self.prime {
            return magnitude(bytes, self.bits).map(Some);
        }
        if let Some(trial) = &mut self.trial {
            let base = magnitude(bytes, trial.candidate.num_bits())?;
            if !trial.accepts(&base)? {
                self.trial = None;
            }
        } else if self.bits < SIEVE_THRESHOLD {
            self.words.extend(word.to_be_bytes());
            let length = (self.bits as usize).div_ceil(32) * 4;
            if self.words.len() < length {
                return Ok(None);
            }
            let mut n = BigNum::from_slice(&self.words)?;
            self.words.clear();
            if n.num_bits() > self.bits {
                n.mask_bits(self.bits)?;
            }
            n.set_bit(self.bits - 1)?;
            if self.bits > 2 {
                n.set_bit(0)?;
            }
            if self.bits < 4 {
                return Ok(Some(n));
            }
            if self.bits > 6 {
                for factor in SMALL_FACTORS {
                    if n.mod_word(factor.into())? == 0 {
                        return Ok(None);
                    }
                }
            }
            small = Some(n);
        } else {
            let mut n = magnitude(bytes, self.bits)?;
            n.set_bit(self.bits - 1)?;
            self.sieve = Some(Sieve::new(n, self.bits)?);
        }
        loop {
            if self.trial.is_none() {
                let candidate = if let Some(n) = small.take() {
                    n
                } else if let Some(sieve) = &mut self.sieve {
                    let Some(n) = sieve.next(self.bits)? else {
                        self.sieve = None;
                        return Ok(None);
                    };
                    n
                } else {
                    return Ok(None);
                };
                self.trial = Some(Trial::new(candidate, self.certainty)?);
            }
            if self.trial.as_ref().unwrap().remaining != 0 {
                return Ok(None);
            }
            let mut trial = self.trial.take().unwrap();
            // OpenSSL supplies the additional independent primality check
            // for large candidates without advancing the Java Random.
            if trial.candidate.num_bits() >= 100
                && !trial
                    .candidate
                    .is_prime_fasttest(0, &mut trial.context, true)?
            {
                continue;
            }
            if trial.candidate.num_bits() != self.bits {
                self.sieve = None;
                return Ok(None);
            }
            return Ok(Some(trial.candidate));
        }
    }
}

pub(super) fn link<T: 'static>(linker: &mut Linker<T>) -> Result<()> {
    linker.func_wrap(
        abi::MODULE,
        Import::BigIntegerRandom.name(),
        |mut caller: Caller<'_, T>,
         state: Option<Handle>,
         input: Option<GuestArray>,
         word: i32,
         bits: i32,
         certainty: i32,
         prime: i32|
         -> Result<(Handle, i32)> {
            let Some(state) = state else {
                ensure!(
                    bits >= 0 && (prime == 0 || (2..=500_000_001).contains(&bits)),
                    "invalid bit count"
                );
                if bits == 0 {
                    return Ok((ExternRef::new(&mut caller, BigNum::new()?)?, 0));
                }
                let generation = Generation {
                    bits,
                    certainty,
                    prime: prime != 0,
                    words: Vec::new(),
                    sieve: None,
                    trial: None,
                };
                let request = generation.request();
                return Ok((ExternRef::new(&mut caller, generation)?, request));
            };
            let bytes = if let Some(input) = input {
                let len = input.len(&caller)?;
                input.with_i8_range(&mut caller, 0, len as usize, |bytes| bytes.to_vec())?
            } else {
                Vec::new()
            };
            let generator = state
                .data_mut(&mut caller)?
                .and_then(|v| v.downcast_mut::<Generation>())
                .context("invalid random integer state")?;
            if let Some(value) = generator.advance(word, bytes)? {
                return Ok((ExternRef::new(&mut caller, value)?, 0));
            }
            let request = generator.request();
            Ok((state, request))
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::BigIntegerPrime.name(),
        |mut caller: Caller<'_, T>,
         input: Handle,
         certainty: i32,
         next: i32|
         -> Result<(Handle, i32)> {
            if next == 0 && certainty <= 0 {
                return Ok((input, 1));
            }
            let mut n = BigNumRef::to_owned(value(&caller, &input)?)?;
            if next != 0 && n.is_negative() {
                return Ok((input, -1));
            }
            if n.num_bits() > 500_000_001 {
                return Ok((input, -2));
            }
            let mut ctx = BigNumContext::new()?;
            if next == 0 {
                n.set_negative(false);
                return Ok((input, i32::from(n.is_prime_fasttest(0, &mut ctx, true)?)));
            }
            if n.num_bits() < 2 {
                n = BigNum::from_u32(2)?;
            } else {
                let step = if n.is_odd() { 2 } else { 1 };
                n.add_word(step)?;
                while !n.is_prime_fasttest(0, &mut ctx, true)? {
                    n.add_word(2)?;
                }
            }
            Ok((ExternRef::new(&mut caller, n)?, 1))
        },
    )?;
    Ok(())
}
