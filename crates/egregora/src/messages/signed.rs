//! The signatures of messages (`specs/003-messages` FR-002, FR-003; research R3, R4).
//!
//! The one module that names the signature library (Principle XII). A member signs through the
//! [`Signer`] its application hands in — egregora makes no key (Principle I) — and every message
//! from another member is checked with Ed25519, strictly: a signature that is not canonical, or a
//! key of small order, is refused, so one message has one valid signature (RFC 8032 §5.1.7).

use ed25519_dalek::{Signature, VerifyingKey};

use crate::contract::MemberKey;
use crate::wire::SIGNATURE;

/// What the probe signs at start: bytes no message's signed bytes begin with, so the probe's
/// signature can never stand for a message's.
#[cfg(any(test, feature = "tokio"))]
const PROBE: &[u8] = b"egregora signer probe v1";

/// The member's own signer, which the application hands in at start: its key, and Ed25519
/// signatures by it (`contracts/api.md`).
pub trait Signer: Send + 'static {
    /// The member's own key: the one its links prove.
    fn key(&self) -> MemberKey;

    /// The Ed25519 signature of `bytes` by the member's key, without prehash (RFC 8032 §5.1.6).
    fn sign(&self, bytes: &[u8]) -> [u8; SIGNATURE];
}

/// An origin's key, decompressed once and kept, so each of its messages costs one check and no
/// decompression (research R3).
#[derive(Clone)]
pub(crate) struct Key(VerifyingKey);

impl Key {
    /// The key of `member`, or `None` for bytes that are no point of the curve.
    pub(crate) fn new(member: &MemberKey) -> Option<Key> {
        VerifyingKey::from_bytes(&member.0).ok().map(Key)
    }

    /// Whether `signature` is this key's over `bytes`, checked strictly.
    pub(crate) fn checks(&self, bytes: &[u8], signature: &[u8; SIGNATURE]) -> bool {
        self.0.verify_strict(bytes, &Signature::from_bytes(signature)).is_ok()
    }
}

/// Checks that a signer signs for `member`: its key is the member's, and a signature it makes checks
/// under it; or says why not, for the start's refusal.
#[cfg(any(test, feature = "tokio"))]
pub(crate) fn probe<S: Signer + ?Sized>(signer: &S, member: MemberKey) -> Result<(), &'static str> {
    if signer.key() != member {
        return Err("names another key than the member's");
    }
    let key = Key::new(&member).ok_or("names a key that is no point of the curve")?;
    if !key.checks(PROBE, &signer.sign(PROBE)) {
        return Err("signs with another key than the one it names");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::Throwaway;

    /// A signature checks under its key alone, over its bytes alone.
    #[test]
    fn a_signature_checks_under_its_key_alone() {
        let (one, two) = (Throwaway::new(1), Throwaway::new(2));
        let signature = one.sign(b"bytes");
        let key = Key::new(&one.key()).unwrap();
        assert!(key.checks(b"bytes", &signature));
        assert!(!key.checks(b"other", &signature));
        assert!(!Key::new(&two.key()).unwrap().checks(b"bytes", &signature));
    }

    /// A signature whose scalar is not reduced, the same point otherwise, is refused: one message
    /// has one valid signature (RFC 8032 §5.1.7).
    #[test]
    fn a_signature_not_canonical_is_refused() {
        let one = Throwaway::new(1);
        let mut signature = one.sign(b"bytes");
        // S + L, where L is the order of the group: the same signature to a lax check.
        const L: [u8; 32] = [
            0xed, 0xd3, 0xf5, 0x5c, 0x1a, 0x63, 0x12, 0x58, 0xd6, 0x9c, 0xf7, 0xa2, 0xde, 0xf9, 0xde, 0x14, 0, 0, 0, 0, 0, 0,
            0, 0, 0, 0, 0, 0, 0, 0, 0, 0x10,
        ];
        let mut carry = 0u16;
        for (byte, add) in signature[32..].iter_mut().zip(L) {
            let sum = u16::from(*byte) + u16::from(add) + carry;
            *byte = sum as u8;
            carry = sum >> 8;
        }
        assert!(!Key::new(&one.key()).unwrap().checks(b"bytes", &signature));
    }

    /// A key of small order is refused, whatever it is said to sign: the identity point signs
    /// anything to a lax check.
    #[test]
    fn a_weak_key_is_refused() {
        let mut identity = [0u8; 32];
        identity[0] = 1;
        let key = Key::new(&MemberKey(identity)).unwrap();
        let mut signature = [0u8; 64];
        signature[0] = 1;
        assert!(!key.checks(b"bytes", &signature));
    }

    /// The probe refuses a signer naming another key than the member's, and one signing with
    /// another key than the one it names.
    #[test]
    fn the_probe_refuses_a_wrong_signer() {
        let (one, two) = (Throwaway::new(1), Throwaway::new(2));
        assert_eq!(probe(&one, one.key()), Ok(()));
        assert_eq!(probe(&one, two.key()), Err("names another key than the member's"));
        let liar = Throwaway::lying(1, 2);
        assert_eq!(probe(&liar, one.key()), Err("signs with another key than the one it names"));
    }
}
