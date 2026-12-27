//! The limits of a group's messages (`specs/003-messages`, *Limits*, FR-017; research R15).
//!
//! Each a member may set per group, within its range: a small board and a server run the same
//! protocol with other budgets (Principle XVII, tuned both ways). What every member of a group must
//! apply alike — the window, a content name, a frame of names — is a constant of the wire instead.

use crate::core::ConfigError;
use crate::wire::MAX_BODY;

/// A kibibyte.
const KIB: usize = 1024;

/// A mebibyte.
const MIB: usize = 1024 * KIB;

/// The limits of a group's messages; [`Limits::default`] gives the specification's defaults.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    /// Origins a window is kept for: 64 to 65 536.
    pub origins: usize,
    /// A body under this many bytes is pushed eagerly on a direct path: 0 to the bound of a body.
    pub eager_direct: usize,
    /// A body under this many bytes is pushed eagerly on a relayed path: 0 to the bound of a body.
    pub eager_relayed: usize,
    /// The safety deadline before a body is asked for, in round-trip times: 1 to 32.
    pub safety_factor: u64,
    /// The least safety deadline, in milliseconds: 1 to 60 000.
    pub safety_minimum_ms: u64,
    /// The greatest safety deadline, and the deadline with no round-trip time measured, in
    /// milliseconds: 1 to 60 000, no less than the least.
    pub safety_maximum_ms: u64,
    /// Announcers remembered per missing body: 1 to 16.
    pub announcers: usize,
    /// Requests for bodies in flight to one neighbour at once: 1 to 128.
    pub asks: usize,
    /// Bodies waited for at once: 64 to 65 536.
    pub waits: usize,
    /// Bytes of the names waited for: 64 KiB to 64 MiB.
    pub wait_bytes: usize,
    /// Names waiting for one neighbour: 16 to 4096.
    pub names: usize,
    /// Bytes of the names waiting for one neighbour: 4 KiB to 1 MiB.
    pub name_bytes: usize,
    /// Bodies kept to answer a request: 0 to 65 536.
    pub kept: usize,
    /// Bytes of the bodies kept: 0 to 64 MiB.
    pub kept_bytes: usize,
    /// How long a body is kept, in milliseconds: 1 000 to 600 000.
    pub keep_ms: u64,
    /// Messages held while the judge holds their origin: 0 to 65 536.
    pub held: usize,
    /// Bytes of the messages held: 0 to 64 MiB.
    pub held_bytes: usize,
    /// Bytes of the credentials kept: 64 KiB to 64 MiB.
    pub credentials_bytes: usize,
    /// Content names remembered: 0 to 65 536.
    pub contents: usize,
}

impl Default for Limits {
    /// The defaults of `specs/003-messages`, *Limits*.
    fn default() -> Limits {
        Limits {
            origins: 8192,
            eager_direct: 16 * KIB,
            eager_relayed: 0,
            safety_factor: 8,
            safety_minimum_ms: 50,
            safety_maximum_ms: 1000,
            announcers: 8,
            asks: 32,
            waits: 4096,
            wait_bytes: MIB,
            names: 256,
            name_bytes: 64 * KIB,
            kept: 4096,
            kept_bytes: 4 * MIB,
            keep_ms: 60_000,
            held: 1024,
            held_bytes: MIB,
            credentials_bytes: 4 * MIB,
            contents: 8192,
        }
    }
}

impl Limits {
    /// Checks every limit against its range, naming the first one outside it.
    pub fn validate(&self) -> Result<(), ConfigError> {
        let size = |value: usize, low: usize, high: usize| (value as u64, (low..=high).contains(&value));
        let time = |value: u64, low: u64, high: u64| (value, (low..=high).contains(&value));
        let ordered = self.safety_minimum_ms <= self.safety_maximum_ms;
        let checks = [
            ("origins", size(self.origins, 64, 65_536), "64 to 65536"),
            ("eager_direct", size(self.eager_direct, 0, MAX_BODY), "0 to the bound of a body"),
            ("eager_relayed", size(self.eager_relayed, 0, MAX_BODY), "0 to the bound of a body"),
            ("safety_factor", time(self.safety_factor, 1, 32), "1 to 32"),
            ("safety_minimum_ms", time(self.safety_minimum_ms, 1, 60_000), "1 to 60000"),
            ("safety_maximum_ms", time(self.safety_maximum_ms, 1, 60_000), "1 to 60000"),
            ("safety_maximum_ms", (self.safety_maximum_ms, ordered), "no less than safety_minimum_ms"),
            ("announcers", size(self.announcers, 1, 16), "1 to 16"),
            ("asks", size(self.asks, 1, 128), "1 to 128"),
            ("waits", size(self.waits, 64, 65_536), "64 to 65536"),
            ("wait_bytes", size(self.wait_bytes, 64 * KIB, 64 * MIB), "64 KiB to 64 MiB"),
            ("names", size(self.names, 16, 4096), "16 to 4096"),
            ("name_bytes", size(self.name_bytes, 4 * KIB, MIB), "4 KiB to 1 MiB"),
            ("kept", size(self.kept, 0, 65_536), "0 to 65536"),
            ("kept_bytes", size(self.kept_bytes, 0, 64 * MIB), "0 to 64 MiB"),
            ("keep_ms", time(self.keep_ms, 1000, 600_000), "1000 to 600000"),
            ("held", size(self.held, 0, 65_536), "0 to 65536"),
            ("held_bytes", size(self.held_bytes, 0, 64 * MIB), "0 to 64 MiB"),
            ("credentials_bytes", size(self.credentials_bytes, 64 * KIB, 64 * MIB), "64 KiB to 64 MiB"),
            ("contents", size(self.contents, 0, 65_536), "0 to 65536"),
        ];
        match checks.into_iter().find(|(_, (_, within), _)| !within) {
            Some((option, (value, _), range)) => Err(ConfigError { option, value, range }),
            None => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The defaults are within their ranges.
    #[test]
    fn the_defaults_are_valid() {
        assert_eq!(Limits::default().validate(), Ok(()));
    }

    /// A limit outside its range is refused, naming the option, its value and the range; both ends
    /// of a range are taken.
    #[test]
    fn a_limit_outside_its_range_is_named() {
        let refused = Limits { announcers: 17, ..Limits::default() }.validate();
        assert_eq!(refused, Err(ConfigError { option: "announcers", value: 17, range: "1 to 16" }));
        let refused = Limits { safety_minimum_ms: 900, safety_maximum_ms: 800, ..Limits::default() }.validate();
        let range = "no less than safety_minimum_ms";
        assert_eq!(refused, Err(ConfigError { option: "safety_maximum_ms", value: 800, range }));
        let ends = Limits { kept: 0, kept_bytes: 0, held: 65_536, origins: 64, eager_direct: MAX_BODY, ..Limits::default() };
        assert_eq!(ends.validate(), Ok(()));
    }
}
