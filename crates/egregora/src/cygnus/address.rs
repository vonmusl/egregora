//! The adapter's address, version 1 (`specs/001-links/features/005-cygnus-adapter/contracts/cygnus.md`;
//! research R3): the member's key, then the IP addresses and ports it is reached at. Pure — `core` and
//! `alloc` alone (Principle XVII) —, and read strictly: one address, one byte string.

use alloc::vec::Vec;
use core::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};

use crate::contract::{Address, MAX_ADDRESS, MemberKey};

/// The format's version, its first byte.
pub const VERSION: u8 = 1;

/// The bytes of a member's key.
const KEY: usize = 32;

/// The bytes before the first locator: the version and the key.
const HEAD: usize = 1 + KEY;

/// The family byte of an IPv4 locator.
const V4: u8 = 4;

/// The family byte of an IPv6 locator.
const V6: u8 = 6;

/// The bytes of an IPv4 locator: its family byte, the address and the port.
const V4_LEN: usize = 1 + 4 + 2;

/// The bytes of an IPv6 locator: its family byte, the address and the port.
const V6_LEN: usize = 1 + 16 + 2;

/// Why bytes do not read as an address of version 1, and where.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Unreadable {
    /// Too short to hold the version and the key.
    #[error("{len} bytes, fewer than the {HEAD} of a version and a key")]
    Short {
        /// The bytes there are.
        len: usize,
    },
    /// Another version than the one this format is.
    #[error("version {found}, where only version {VERSION} exists")]
    Version {
        /// The version found.
        found: u8,
    },
    /// A locator whose family byte is neither 4 nor 6 — or a byte after the last locator.
    #[error("family byte {found} at byte {at}, neither {V4} nor {V6}")]
    Family {
        /// The byte found.
        found: u8,
        /// Where.
        at: usize,
    },
    /// A locator cut short — or a byte after the last locator that starts one.
    #[error("a locator cut short at byte {at}, {missing} bytes missing")]
    Cut {
        /// Where the locator starts.
        at: usize,
        /// The bytes it lacks.
        missing: usize,
    },
}

/// The bytes `locator` is written as.
fn locator_bytes(locator: &SocketAddr) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(V6_LEN);
    match locator {
        SocketAddr::V4(v4) => {
            bytes.push(V4);
            bytes.extend_from_slice(&v4.ip().octets());
        }
        SocketAddr::V6(v6) => {
            bytes.push(V6);
            bytes.extend_from_slice(&v6.ip().octets());
        }
    }
    bytes.extend_from_slice(&locator.port().to_be_bytes());
    bytes
}

/// The address of the member of key `key`, reached at `locators`: as many whole locators as fit in
/// the address's bound, in their order.
pub fn address(key: MemberKey, locators: &[SocketAddr]) -> Address {
    let mut bytes = Vec::with_capacity(MAX_ADDRESS);
    bytes.push(VERSION);
    bytes.extend_from_slice(&key.0);
    for locator in locators {
        let written = locator_bytes(locator);
        if bytes.len() + written.len() > MAX_ADDRESS {
            break;
        }
        bytes.extend_from_slice(&written);
    }
    // Never over the bound: the head is 33 bytes, and a locator goes in only when it fits.
    Address::new(bytes).unwrap_or_else(|_| unreachable!("an address is written within its bound"))
}

/// The key and the locators `address` names, or why it does not read as an address of version 1.
pub fn read(address: &Address) -> Result<(MemberKey, Vec<SocketAddr>), Unreadable> {
    let bytes = address.as_bytes();
    let Some((head, mut rest)) = bytes.split_first_chunk::<HEAD>() else {
        return Err(Unreadable::Short { len: bytes.len() });
    };
    if head[0] != VERSION {
        return Err(Unreadable::Version { found: head[0] });
    }
    let mut key = [0u8; KEY];
    key.copy_from_slice(&head[1..]);
    let mut locators = Vec::new();
    let mut at = HEAD;
    while let Some((&family, after)) = rest.split_first() {
        let len = match family {
            V4 => V4_LEN,
            V6 => V6_LEN,
            found => return Err(Unreadable::Family { found, at }),
        };
        if rest.len() < len {
            return Err(Unreadable::Cut { at, missing: len - rest.len() });
        }
        let (ip, port) = after[..len - 1].split_at(len - 3);
        let port = u16::from_be_bytes([port[0], port[1]]);
        let ip: IpAddr = if family == V4 {
            let mut v4 = [0u8; 4];
            v4.copy_from_slice(ip);
            Ipv4Addr::from(v4).into()
        } else {
            let mut v6 = [0u8; 16];
            v6.copy_from_slice(ip);
            Ipv6Addr::from(v6).into()
        };
        locators.push(SocketAddr::new(ip, port));
        rest = &rest[len..];
        at += len;
    }
    Ok((MemberKey(key), locators))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A key whose bytes count up from one.
    fn key() -> MemberKey {
        MemberKey(core::array::from_fn(|place| u8::try_from(place + 1).unwrap_or(0)))
    }

    /// The bytes of an address, read whole.
    fn bytes(bytes: &[u8]) -> Address {
        Address::new(bytes.to_vec()).unwrap()
    }

    /// A key alone is the version and the key; read back, it names no locator.
    #[test]
    fn a_key_alone_is_its_version_and_its_key() {
        let written = address(key(), &[]);
        let mut expected = vec![1];
        expected.extend(1..=32u8);
        assert_eq!(written.as_bytes(), &expected[..]);
        assert_eq!(read(&written), Ok((key(), vec![])));
    }

    /// An IPv4 and an IPv6 locator, byte for byte against the format, and read back in their order.
    #[test]
    fn locators_are_written_byte_for_byte() {
        let locators: [SocketAddr; 2] = ["192.0.2.7:7523".parse().unwrap(), "[2001:db8::1]:443".parse().unwrap()];
        let written = address(key(), &locators);
        let mut expected = vec![1];
        expected.extend(1..=32u8);
        expected.extend([4, 192, 0, 2, 7, 0x1d, 0x63]);
        expected.extend([6, 0x20, 0x01, 0x0d, 0xb8, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0x01, 0xbb]);
        assert_eq!(written.as_bytes(), &expected[..]);
        assert_eq!(read(&written), Ok((key(), locators.to_vec())));
    }

    /// As many whole locators as fit in 256 bytes, and no more: 11 of IPv6 after the head (33 + 11 × 19
    /// = 242), and two of IPv4 in the 14 bytes left.
    #[test]
    fn an_address_holds_what_fits_and_no_more() {
        let v6: Vec<SocketAddr> = (0..20u16).map(|port| SocketAddr::new(Ipv6Addr::LOCALHOST.into(), port)).collect();
        let written = address(key(), &v6);
        assert_eq!(written.as_bytes().len(), 242);
        assert_eq!(read(&written).unwrap().1, v6[..11].to_vec());
        let mut mixed = v6[..11].to_vec();
        mixed.extend((0..3u16).map(|port| SocketAddr::new(Ipv4Addr::LOCALHOST.into(), port)));
        let written = address(key(), &mixed);
        assert_eq!(written.as_bytes().len(), 256);
        assert_eq!(read(&written).unwrap().1, mixed[..13].to_vec());
    }

    /// Too short, another version, another family byte, a cut locator and a byte after the last one:
    /// each refused, naming why and where.
    #[test]
    fn what_does_not_read_is_refused_naming_why() {
        let whole = address(key(), &["192.0.2.7:7523".parse().unwrap()]);
        let whole = whole.as_bytes();
        assert_eq!(read(&bytes(&whole[..32])), Err(Unreadable::Short { len: 32 }));
        let mut other = whole.to_vec();
        other[0] = 2;
        assert_eq!(read(&bytes(&other)), Err(Unreadable::Version { found: 2 }));
        let mut family = whole.to_vec();
        family[33] = 5;
        assert_eq!(read(&bytes(&family)), Err(Unreadable::Family { found: 5, at: 33 }));
        assert_eq!(read(&bytes(&whole[..39])), Err(Unreadable::Cut { at: 33, missing: 1 }));
        let mut trailing = whole.to_vec();
        trailing.push(9);
        assert_eq!(read(&bytes(&trailing)), Err(Unreadable::Family { found: 9, at: 40 }));
        let mut starting = whole.to_vec();
        starting.push(6);
        assert_eq!(read(&bytes(&starting)), Err(Unreadable::Cut { at: 40, missing: 18 }));
        assert!(Unreadable::Family { found: 9, at: 40 }.to_string().contains("family byte 9 at byte 40"));
    }
}
