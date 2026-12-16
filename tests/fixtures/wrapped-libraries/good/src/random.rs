// The system's randomness names getrandom, where it may.
fn fill(bytes: &mut [u8]) { getrandom::fill(bytes).ok(); }
