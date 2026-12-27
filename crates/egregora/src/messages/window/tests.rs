//! The window of each origin (`specs/003-messages` FR-006; research R2).

use super::*;

/// The member of the tests.
const OWN: MemberKey = MemberKey([1; 32]);

/// An origin.
const A: MemberKey = MemberKey([2; 32]);

/// In order and out of order, each sequence is applied once; a repeat is refused.
#[test]
fn each_sequence_is_applied_once() {
    let mut windows = Windows::new(OWN, 8);
    for sequence in [1, 3, 2, 5, 4] {
        assert_eq!(windows.mark(A, 1, sequence), Ok(()), "{sequence}");
    }
    for sequence in 1..=5 {
        assert_eq!(windows.check(A, 1, sequence), Err(Refusal::Repeated), "{sequence}");
        assert_eq!(windows.mark(A, 1, sequence), Err(Refusal::Repeated), "{sequence}");
    }
    assert_eq!(windows.check(A, 1, 6), Ok(()));
}

/// A sequence 1023 behind the top is still told apart; one 1024 behind is late.
#[test]
fn the_window_holds_1024_sequences() {
    let mut windows = Windows::new(OWN, 8);
    windows.mark(A, 1, 2000).unwrap();
    assert_eq!(windows.check(A, 1, 2000 - 1023), Ok(()));
    windows.mark(A, 1, 2000 - 1023).unwrap();
    assert_eq!(windows.check(A, 1, 2000 - 1023), Err(Refusal::Repeated));
    assert_eq!(windows.check(A, 1, 2000 - 1024), Err(Refusal::Late));
}

/// A top that jumps keeps the marks that stay inside the window, and drops the rest.
#[test]
fn a_jump_keeps_what_stays_inside() {
    let mut windows = Windows::new(OWN, 8);
    for sequence in [10, 70, 130] {
        windows.mark(A, 1, sequence).unwrap();
    }
    windows.mark(A, 1, 1100).unwrap();
    assert_eq!(windows.check(A, 1, 130), Err(Refusal::Repeated));
    assert_eq!(windows.check(A, 1, 131), Ok(()));
    assert_eq!(windows.check(A, 1, 70), Err(Refusal::Late));
    windows.mark(A, 1, 5000).unwrap();
    assert_eq!(windows.check(A, 1, 1100), Err(Refusal::Late));
    assert_eq!(windows.check(A, 1, 4999), Ok(()));
}

/// A greater incarnation starts the window again; a lower one is refused.
#[test]
fn incarnations_only_grow() {
    let mut windows = Windows::new(OWN, 8);
    windows.mark(A, 2, 9).unwrap();
    assert_eq!(windows.check(A, 1, 100), Err(Refusal::Earlier));
    assert_eq!(windows.mark(A, 3, 1), Ok(()));
    assert_eq!(windows.check(A, 3, 9), Ok(()));
    assert_eq!(windows.check(A, 2, 10), Err(Refusal::Earlier));
    assert_eq!(windows.incarnation(A), Some(3));
}

/// The member's own messages are refused, and past the bound of origins a new one is refused while
/// the known ones go on.
#[test]
fn own_and_too_many_origins_are_refused() {
    let mut windows = Windows::new(OWN, 2);
    assert_eq!(windows.check(OWN, 1, 1), Err(Refusal::Own));
    windows.mark(A, 1, 1).unwrap();
    windows.mark(MemberKey([3; 32]), 1, 1).unwrap();
    assert_eq!(windows.mark(MemberKey([4; 32]), 1, 1), Err(Refusal::OriginsFull));
    assert_eq!(windows.mark(A, 1, 2), Ok(()));
    assert_eq!(windows.len(), 2);
}

/// `check` changes nothing; `mark` alone does.
#[test]
fn check_changes_nothing() {
    let mut windows = Windows::new(OWN, 8);
    assert_eq!(windows.check(A, 1, 1), Ok(()));
    assert_eq!(windows.check(A, 1, 1), Ok(()));
    assert_eq!(windows.len(), 0);
    windows.mark(A, 1, 1).unwrap();
    assert_eq!(windows.len(), 1);
}

/// A range is covered when every sequence is applied or refused anyway, reading at most the
/// window's words.
#[test]
fn ranges_are_covered() {
    let mut windows = Windows::new(OWN, 8);
    for sequence in 1..=200 {
        windows.mark(A, 2, sequence).unwrap();
    }
    assert!(windows.covers(A, 2, 1, 200));
    assert!(windows.covers(A, 2, 64, 128));
    assert!(!windows.covers(A, 2, 150, 201));
    assert!(windows.covers(A, 1, 1, 1000), "an earlier incarnation needs nothing");
    assert!(!windows.covers(A, 3, 1, 1));
    assert!(windows.covers(OWN, 9, 1, 9));
    assert!(!windows.covers(MemberKey([9; 32]), 1, 1, 1));
    windows.mark(A, 2, 202).unwrap();
    assert!(!windows.covers(A, 2, 199, 202));
    windows.mark(A, 2, 5000).unwrap();
    assert!(windows.covers(A, 2, 1, 3000), "too far behind is refused anyway");
}
