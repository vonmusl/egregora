# Random

**Where egregora's draws come from: a trait, the system's randomness, and a seeded generator for the simulation.**

---

## 💡 About

🎲 The views draw at random — the neighbour a full view drops, the reserve member asked, the order walks leave in — so `random::Random` is a trait of one method, `next_u64`, that the application passes in. `OsRandom` (feature `os-random`) reads the system's randomness through getrandom, 256 bytes at a time; it refuses to start when the system gives none, and panics if the system fails after it has answered once, for then nothing else in the program can be trusted to draw either.

🌱 `Seeded` is xoshiro256** seeded through SplitMix64: the same seed gives the same draws on every machine, which is what makes a simulated run repeatable ([sim.md](sim.md)). It is for tests and simulations only: it is not a cryptographic generator, and egregora draws nothing secret.

📏 A draw below `n` uses Lemire's method, so no member or neighbour is favoured by a modulo.
