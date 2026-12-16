//! Randomness (research R4): every draw of the core comes from a [`Random`] given when a host
//! starts, so that a draw cannot be steered by whoever knows a rule, and members that start together
//! do not all choose alike.
//!
//! [`OsRandom`] (feature `os-random`) draws from the operating system; [`Seeded`] is the
//! simulation's generator, xoshiro256\*\*, so that one seed gives one run (`specs/001-links`
//! FR-011). A seeded generator is predictable by design: it is for tests and simulations only.

/// A source of random 64-bit numbers.
pub trait Random: Send + 'static {
    /// The next number, every value equally likely.
    fn next_u64(&mut self) -> u64;
}

/// A number drawn uniformly below `bound`, which must be above zero, without the bias a plain
/// remainder has: Lemire's multiply-and-shift, drawing again in the rare case it would lean.
pub(crate) fn below(random: &mut dyn Random, bound: u64) -> u64 {
    debug_assert!(bound > 0, "a draw below zero");
    let threshold = bound.wrapping_neg() % bound;
    loop {
        let product = u128::from(random.next_u64()) * u128::from(bound);
        if (product as u64) >= threshold {
            return (product >> 64) as u64;
        }
    }
}

/// One step of SplitMix64, which spreads a seed over the four words of [`Seeded`]'s state, as the
/// authors of xoshiro advise.
fn split_mix(state: &mut u64) -> u64 {
    *state = state.wrapping_add(0x9e37_79b9_7f4a_7c15);
    let mut z = *state;
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

/// xoshiro256\*\*, seeded: the same seed gives the same numbers on every machine. For simulations
/// and tests; never for a member on a real network.
#[derive(Debug, Clone)]
pub struct Seeded {
    state: [u64; 4],
}

impl Seeded {
    /// A generator from a seed.
    pub fn new(seed: u64) -> Seeded {
        let mut spread = seed;
        Seeded { state: [split_mix(&mut spread), split_mix(&mut spread), split_mix(&mut spread), split_mix(&mut spread)] }
    }
}

impl Random for Seeded {
    /// The next number of xoshiro256\*\*.
    fn next_u64(&mut self) -> u64 {
        let s = &mut self.state;
        let result = s[1].wrapping_mul(5).rotate_left(7).wrapping_mul(9);
        let t = s[1] << 17;
        s[2] ^= s[0];
        s[3] ^= s[1];
        s[1] ^= s[2];
        s[0] ^= s[3];
        s[2] ^= t;
        s[3] = s[3].rotate_left(45);
        result
    }
}

/// The operating system's randomness was not available.
#[cfg(feature = "os-random")]
#[derive(Debug, thiserror::Error)]
#[error("drawing from the operating system's randomness failed: {cause}")]
pub struct RandomError {
    /// The system's reason.
    pub cause: String,
}

/// Numbers from the operating system's randomness, read 256 bytes at a time.
#[cfg(feature = "os-random")]
pub struct OsRandom {
    buffer: [u8; 256],
    used: usize,
}

#[cfg(feature = "os-random")]
impl OsRandom {
    /// A source that has already read once from the system, so a system without randomness is
    /// refused here rather than at a draw.
    pub fn new() -> Result<OsRandom, RandomError> {
        let mut buffer = [0; 256];
        getrandom::fill(&mut buffer).map_err(|error| RandomError { cause: error.to_string() })?;
        Ok(OsRandom { buffer, used: 0 })
    }
}

#[cfg(feature = "os-random")]
impl Random for OsRandom {
    /// The next eight bytes of the buffer, refilled from the system when it runs out. The system
    /// answered once already ([`OsRandom::new`]); should it fail later, the host stops rather than
    /// draw anything predictable (Principle II).
    fn next_u64(&mut self) -> u64 {
        if self.used + 8 > self.buffer.len() {
            if let Err(error) = getrandom::fill(&mut self.buffer) {
                panic!("the operating system's randomness failed after it had answered: {error}");
            }
            self.used = 0;
        }
        let mut word = [0; 8];
        word.copy_from_slice(&self.buffer[self.used..self.used + 8]);
        self.used += 8;
        u64::from_le_bytes(word)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The reference output of xoshiro256\*\* for the state {1, 2, 3, 4}, as its authors' C code
    /// gives it.
    #[test]
    fn seeded_follows_the_reference() {
        let mut generator = Seeded { state: [1, 2, 3, 4] };
        let first: Vec<u64> = (0..3).map(|_| generator.next_u64()).collect();
        assert_eq!(first, [11520, 0, 1509978240]);
    }

    /// One seed gives one sequence; another seed another.
    #[test]
    fn a_seed_gives_one_sequence() {
        let a: Vec<u64> = { let mut g = Seeded::new(7); (0..8).map(|_| g.next_u64()).collect() };
        let b: Vec<u64> = { let mut g = Seeded::new(7); (0..8).map(|_| g.next_u64()).collect() };
        let c: Vec<u64> = { let mut g = Seeded::new(8); (0..8).map(|_| g.next_u64()).collect() };
        assert_eq!(a, b);
        assert_ne!(a, c);
    }

    /// Draws below a bound stay below it and reach every value, about equally often.
    #[test]
    fn a_draw_below_a_bound_is_uniform() {
        let mut generator = Seeded::new(1);
        let mut counts = [0u32; 6];
        for _ in 0..60_000 {
            counts[below(&mut generator, 6) as usize] += 1;
        }
        assert!(counts.iter().all(|count| (9_000..11_000).contains(count)), "{counts:?}");
        assert_eq!(below(&mut generator, 1), 0);
    }

    /// The system's randomness answers, and two draws differ.
    #[cfg(feature = "os-random")]
    #[test]
    fn the_system_answers() {
        let mut random = OsRandom::new().unwrap();
        let draws: Vec<u64> = (0..40).map(|_| random.next_u64()).collect();
        assert!(draws.windows(2).any(|pair| pair[0] != pair[1]));
    }
}
