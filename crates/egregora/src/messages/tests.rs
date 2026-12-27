//! A group's messages, without links (`specs/003-messages` FR-001 to FR-016; research R1 to R16).
//!
//! The tests play the neighbours by hand: they take them as the views would, hand over what they
//! send, and read what the group asks to send and tell.

use alloc::sync::Arc;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use super::*;
use crate::sim::Everyone;
use crate::testing::Throwaway;

/// The group of these tests.
const GROUP: GroupId = GroupId([5; 32]);

/// The key of throwaway signer `n`.
fn key(n: u8) -> MemberKey {
    Throwaway::new(n).key()
}

/// The messages of member `n`, in incarnation 1, with `judge`, `credential` and `limits`.
fn messages_with(n: u8, judge: Box<dyn Judge>, credential: Option<&[u8]>, limits: Limits) -> Messages {
    Messages::new(GROUP, key(n), 1, credential, limits, judge)
}

/// The messages of member `n`, whose judge takes everyone.
fn messages(n: u8) -> Messages {
    messages_with(n, Box::new(Everyone), None, Limits::default())
}

/// Takes member `n` as a neighbour, on link `n`.
fn neighbour(messages: &mut Messages, n: u8) -> MemberKey {
    messages.taken(key(n), LinkId(u64::from(n)));
    key(n)
}

/// Origin `n`'s message `sequence` of incarnation `incarnation` in `group`, signed by it.
fn signed_in(group: GroupId, n: u8, incarnation: u64, sequence: u64, body: &[u8], content: Option<&[u8]>) -> Signed {
    let signer = Throwaway::new(n);
    let content = content.map(|bytes| Content::new(bytes).unwrap());
    let bytes = wire::signed_bytes(group, signer.key(), incarnation, sequence, content.as_ref(), body);
    Signed { origin: signer.key(), incarnation, sequence, content, body: Arc::from(body), signature: signer.sign(&bytes) }
}

/// Origin `n`'s message `sequence` in incarnation 1 of the tests' group.
fn signed(n: u8, sequence: u64, body: &[u8]) -> Signed {
    signed_in(GROUP, n, 1, sequence, body, None)
}

/// What a neighbour hands over, and what the group asked for in return.
fn receive(messages: &mut Messages, from: MemberKey, message: Message) -> Vec<Out> {
    let mut out = Vec::new();
    messages.received(from, message, 0, &mut out);
    out
}

/// The events told in `out`.
fn events(out: &[Out]) -> Vec<GroupEvent> {
    out.iter()
        .filter_map(|out| match out {
            Out::Event(event) => Some(event.clone()),
            _ => None,
        })
        .collect()
}

/// The messages sent in `out`, with their neighbour.
fn sends(out: &[Out]) -> Vec<(MemberKey, Message)> {
    out.iter()
        .filter_map(|out| match out {
            Out::Send { to, message } => Some((*to, message.clone())),
            _ => None,
        })
        .collect()
}

/// The neighbours the bodies in `out` went to.
fn bodies_to(out: &[Out]) -> Vec<MemberKey> {
    sends(out).into_iter().filter(|(_, message)| matches!(message, Message::Signed(_))).map(|(to, _)| to).collect()
}

/// The message event of `message`, as the application hears it.
fn heard(message: &Signed) -> GroupEvent {
    GroupEvent::Message {
        origin: message.origin,
        name: Name { origin: message.origin, incarnation: message.incarnation, sequence: message.sequence },
        content: message.content.as_ref().map(Content::shared),
        body: Arc::clone(&message.body),
    }
}

/// A judge whose verdict the test sets, and which counts how often it was asked.
#[derive(Clone)]
struct Set {
    verdict: Arc<Mutex<Verdict>>,
    asked: Arc<AtomicUsize>,
}

impl Set {
    /// A judge that answers `verdict` until the test changes it.
    fn new(verdict: Verdict) -> Set {
        Set { verdict: Arc::new(Mutex::new(verdict)), asked: Arc::new(AtomicUsize::new(0)) }
    }

    /// Changes the answer.
    fn answer(&self, verdict: Verdict) {
        *self.verdict.lock().unwrap() = verdict;
    }

    /// How often it was asked.
    fn asked(&self) -> usize {
        self.asked.load(Ordering::Relaxed)
    }
}

impl Judge for Set {
    /// The answer the test set, counted.
    fn judge(&self, _: &MemberKey, _: Option<&[u8]>) -> Verdict {
        self.asked.fetch_add(1, Ordering::Relaxed);
        *self.verdict.lock().unwrap()
    }
}

/// A judge that takes the members whose credential is `ok`, refuses any other credential, and holds
/// a member with none.
struct ByCredential;

impl Judge for ByCredential {
    /// The verdict the credential says.
    fn judge(&self, _: &MemberKey, credential: Option<&[u8]>) -> Verdict {
        match credential {
            Some(b"ok") => Verdict::Member,
            Some(_) => Verdict::NotMember,
            None => Verdict::Hold,
        }
    }
}

/// A member publishes from sequence 1, one more each time, gives the name back, and pushes the body
/// to every neighbour, applying none of its own (FR-001, FR-002, FR-007).
#[test]
fn publish_names_from_one_and_pushes_to_every_neighbour() {
    let mut one = messages(1);
    let (two, three) = (neighbour(&mut one, 2), neighbour(&mut one, 3));
    let signer = Throwaway::new(1);
    let mut out = Vec::new();
    let first = one.publish(&signer, b"a".to_vec(), None, 0, &mut out).unwrap();
    let second = one.publish(&signer, b"b".to_vec(), None, 0, &mut out).unwrap();
    assert_eq!(first, Name { origin: key(1), incarnation: 1, sequence: 1 });
    assert_eq!(second.sequence, 2);
    assert_eq!(bodies_to(&out), vec![two, three, two, three]);
    assert!(events(&out).is_empty());
    let Some((_, Message::Signed(sent))) = sends(&out).into_iter().next() else { panic!("a body first") };
    let bytes = wire::signed_bytes(GROUP, key(1), 1, 1, None, b"a");
    assert!(Key::new(&key(1)).unwrap().checks(&bytes, &sent.signature));
}

/// A body over the bound and a content name empty or over 64 bytes are refused, naming why, and
/// spend no sequence (FR-001, FR-010, FR-018).
#[test]
fn publish_refuses_what_is_over_its_bounds() {
    let mut one = messages(1);
    let signer = Throwaway::new(1);
    let mut out = Vec::new();
    let large = one.publish(&signer, vec![0; MAX_BODY + 1], None, 0, &mut out);
    assert_eq!(large, Err(PublishError::TooLarge { size: MAX_BODY + 1, limit: MAX_BODY }));
    let empty = one.publish(&signer, Vec::new(), Some(Vec::new()), 0, &mut out);
    assert_eq!(empty, Err(PublishError::Content { size: 0, limit: MAX_CONTENT }));
    let long = one.publish(&signer, Vec::new(), Some(vec![1; 65]), 0, &mut out);
    assert_eq!(long, Err(PublishError::Content { size: 65, limit: MAX_CONTENT }));
    assert_eq!(one.publish(&signer, vec![0; MAX_BODY], None, 0, &mut out).unwrap().sequence, 1);
}

/// A message checked is applied once, heard with its origin and name, and passed on to every other
/// neighbour; a second copy has no effect, is counted, and prunes the link it came on (User Story 1,
/// scenarios 1 and 2; FR-006, FR-007, FR-015).
#[test]
fn a_message_is_applied_once_and_passed_on() {
    let mut one = messages(1);
    let (two, three, four) = (neighbour(&mut one, 2), neighbour(&mut one, 3), neighbour(&mut one, 4));
    let message = signed(9, 1, b"hello");
    let out = receive(&mut one, two, Message::Signed(message.clone()));
    assert_eq!(events(&out), vec![heard(&message)]);
    let mut to = bodies_to(&out);
    to.sort();
    let mut expected = vec![three, four];
    expected.sort();
    assert_eq!(to, expected);

    let again = receive(&mut one, three, Message::Signed(message));
    assert!(events(&again).is_empty() && bodies_to(&again).is_empty());
    assert_eq!(sends(&again), vec![(three, Message::Prune { origin: key(9) })]);
    assert_eq!(one.refusals().repeated, 1);
}

/// What a member that is not a neighbour sends is dropped and counted (FR-008).
#[test]
fn a_member_that_is_not_a_neighbour_is_not_heard() {
    let mut one = messages(1);
    neighbour(&mut one, 2);
    let out = receive(&mut one, key(7), Message::Signed(signed(9, 1, b"x")));
    assert!(out.is_empty());
    assert_eq!(one.refusals().not_neighbour, 1);
}

/// A signature that fails — another body, another group, another sequence, another content name, a
/// key that is no point — is dropped, counted, reaches no neighbour, and spends no origin; the
/// genuine message after a forged copy is applied (User Story 2, scenarios 1 and 3; FR-003; SC-004).
#[test]
fn a_broken_signature_spends_nothing() {
    let mut one = messages_with(1, Box::new(Everyone), None, Limits { origins: 1, ..Limits::default() });
    let (two, three) = (neighbour(&mut one, 2), neighbour(&mut one, 3));
    let genuine = signed(9, 1, b"genuine");
    let forged = Signed { body: Arc::from(&b"forged"[..]), ..genuine.clone() };
    let other_group = signed_in(GroupId([6; 32]), 9, 1, 1, b"genuine", None);
    let other_sequence = Signed { sequence: 2, ..genuine.clone() };
    let other_content = Signed { content: Content::new(b"c"), ..genuine.clone() };
    let no_point = Signed { origin: MemberKey([0xff; 32]), ..genuine.clone() };
    for bad in [forged, other_group, other_sequence, other_content, no_point] {
        let out = receive(&mut one, two, Message::Signed(bad));
        assert!(out.is_empty(), "nothing told or sent: {out:?}");
    }
    assert_eq!(one.refusals().signature, 5);
    assert_eq!(one.origins.len(), 0, "a forgery spends no origin");

    let out = receive(&mut one, two, Message::Signed(genuine.clone()));
    assert_eq!(events(&out), vec![heard(&genuine)]);
    assert_eq!(bodies_to(&out), vec![three]);
}

/// An origin the judge refuses is dropped, counted, and reaches no neighbour (User Story 2,
/// scenario 2; FR-004).
#[test]
fn a_refused_origin_reaches_no_neighbour() {
    let judge = Set::new(Verdict::NotMember);
    let mut one = messages_with(1, Box::new(judge.clone()), None, Limits::default());
    let two = neighbour(&mut one, 2);
    neighbour(&mut one, 3);
    let out = receive(&mut one, two, Message::Signed(signed(9, 1, b"x")));
    assert!(events(&out).is_empty() && bodies_to(&out).is_empty());
    assert_eq!(one.refusals().not_member, 1);
}

/// A held origin's message waits, neither applied nor passed on; a second copy is not kept twice;
/// judged again as a member, it is applied once and passed on (User Story 2, scenario 4; FR-004).
#[test]
fn a_held_origin_waits_for_the_judge() {
    let judge = Set::new(Verdict::Hold);
    let mut one = messages_with(1, Box::new(judge.clone()), None, Limits::default());
    let (two, three) = (neighbour(&mut one, 2), neighbour(&mut one, 3));
    let message = signed(9, 1, b"x");
    assert!(receive(&mut one, two, Message::Signed(message.clone())).is_empty());
    assert!(receive(&mut one, three, Message::Signed(message.clone())).is_empty());
    assert_eq!(one.held.len(), 1);

    judge.answer(Verdict::Member);
    let mut out = Vec::new();
    one.judge_again(0, &mut out);
    assert_eq!(events(&out), vec![heard(&message)]);
    assert_eq!(bodies_to(&out), vec![three]);
    assert!(one.held.is_empty());
}

/// Past the bound of held messages, the oldest is dropped and counted (FR-004).
#[test]
fn the_oldest_held_message_is_dropped_past_the_bound() {
    let limits = Limits { held: 2, ..Limits::default() };
    let mut one = messages_with(1, Box::new(Set::new(Verdict::Hold)), None, limits);
    let two = neighbour(&mut one, 2);
    for sequence in 1..=3 {
        receive(&mut one, two, Message::Signed(signed(9, sequence, b"x")));
    }
    assert_eq!(one.refusals().held_dropped, 1);
    let kept: Vec<u64> = one.held.iter().map(|held| held.message.sequence).collect();
    assert_eq!(kept, vec![2, 3]);
}

/// The judge is asked once per origin, and again when the origin's credential changes or the
/// application says the judge changed (FR-004, FR-005).
#[test]
fn the_judge_is_asked_once_per_origin() {
    let judge = Set::new(Verdict::Member);
    let mut one = messages_with(1, Box::new(judge.clone()), None, Limits::default());
    let two = neighbour(&mut one, 2);
    receive(&mut one, two, Message::Signed(signed(9, 1, b"x")));
    receive(&mut one, two, Message::Signed(signed(9, 2, b"x")));
    assert_eq!(judge.asked(), 1);

    receive(&mut one, two, Message::Credential { origin: key(9), credential: Arc::from(&b"new"[..]) });
    receive(&mut one, two, Message::Signed(signed(9, 3, b"x")));
    assert_eq!(judge.asked(), 2);

    let mut out = Vec::new();
    one.judge_again(0, &mut out);
    receive(&mut one, two, Message::Signed(signed(9, 4, b"x")));
    assert_eq!(judge.asked(), 3);
}

/// A held origin whose credential arrives is judged with it at once: a credential that admits it
/// releases its held messages (FR-005).
#[test]
fn a_credential_releases_a_held_origin() {
    let mut one = messages_with(1, Box::new(ByCredential), None, Limits::default());
    let (two, three) = (neighbour(&mut one, 2), neighbour(&mut one, 3));
    let message = signed(9, 1, b"x");
    assert!(receive(&mut one, two, Message::Signed(message.clone())).is_empty());
    let out = receive(&mut one, two, Message::Credential { origin: key(9), credential: Arc::from(&b"ok"[..]) });
    assert_eq!(events(&out), vec![heard(&message)]);
    let sent = sends(&out);
    let credential = Message::Credential { origin: key(9), credential: Arc::from(&b"ok"[..]) };
    assert_eq!(sent.first(), Some(&(three, credential)), "the credential goes before the body");
    assert_eq!(bodies_to(&out), vec![three]);
}

/// The member's own credential goes to each neighbour once, before its first body there; again
/// after it changed, and again on a new link to the same member (FR-005).
#[test]
fn a_credential_goes_once_per_neighbour() {
    let mut one = messages_with(1, Box::new(Everyone), Some(b"mine"), Limits::default());
    let (two, three) = (neighbour(&mut one, 2), neighbour(&mut one, 3));
    let signer = Throwaway::new(1);
    let credentials = |out: &[Out]| -> Vec<MemberKey> {
        sends(out).into_iter().filter(|(_, message)| matches!(message, Message::Credential { .. })).map(|(to, _)| to).collect()
    };
    let mut out = Vec::new();
    one.publish(&signer, b"a".to_vec(), None, 0, &mut out).unwrap();
    assert_eq!(credentials(&out), vec![two, three]);
    assert!(matches!(sends(&out)[0], (_, Message::Credential { .. })) && matches!(sends(&out)[1], (_, Message::Signed(_))));

    out.clear();
    one.publish(&signer, b"b".to_vec(), None, 0, &mut out).unwrap();
    assert!(credentials(&out).is_empty());

    one.set_credential(Some(b"changed".to_vec())).unwrap();
    out.clear();
    one.publish(&signer, b"c".to_vec(), None, 0, &mut out).unwrap();
    assert_eq!(credentials(&out), vec![two, three]);

    one.taken(two, LinkId(20));
    out.clear();
    one.publish(&signer, b"d".to_vec(), None, 0, &mut out).unwrap();
    assert_eq!(credentials(&out), vec![two]);

    assert!(one.set_credential(Some(Vec::new())).is_err());
    assert!(one.set_credential(Some(vec![0; MAX_CREDENTIAL + 1])).is_err());
}

/// The credentials a member keeps are bounded by their bytes: one past the bound is refused and
/// counted, and its origin judged with none (FR-005).
#[test]
fn the_credentials_kept_are_bounded() {
    let limits = Limits { credentials_bytes: 10, ..Limits::default() };
    let mut one = messages_with(1, Box::new(ByCredential), None, limits);
    let two = neighbour(&mut one, 2);
    receive(&mut one, two, Message::Credential { origin: key(8), credential: Arc::from(&b"12345678"[..]) });
    receive(&mut one, two, Message::Credential { origin: key(9), credential: Arc::from(&b"ok"[..]) });
    assert_eq!(one.refusals().credentials, 0);
    receive(&mut one, two, Message::Credential { origin: key(7), credential: Arc::from(&b"ok"[..]) });
    assert_eq!(one.refusals().credentials, 1);
    assert!(receive(&mut one, two, Message::Signed(signed(7, 1, b"x"))).is_empty(), "held, judged with none");
    assert_eq!(one.held.len(), 1);
}

/// A body goes to one neighbour alone and is heard there with the sender's key; to a member that is
/// not a neighbour, or over the bound, it is refused, naming why (User Story 4; FR-014).
#[test]
fn a_body_goes_to_one_neighbour_alone() {
    let mut one = messages(1);
    let two = neighbour(&mut one, 2);
    neighbour(&mut one, 3);
    let mut out = Vec::new();
    one.send(two, b"yours".to_vec(), &mut out).unwrap();
    assert_eq!(sends(&out), vec![(two, Message::Direct(Arc::from(&b"yours"[..])))]);
    assert_eq!(one.send(key(7), Vec::new(), &mut out), Err(SendToError::NotNeighbour { member: key(7) }));
    let large = one.send(two, vec![0; MAX_BODY + 1], &mut out);
    assert_eq!(large, Err(SendToError::TooLarge { size: MAX_BODY + 1, limit: MAX_BODY }));

    let heard = receive(&mut one, two, Message::Direct(Arc::from(&b"mine"[..])));
    assert_eq!(events(&heard), vec![GroupEvent::Direct { from: two, body: Arc::from(&b"mine"[..]) }]);
    assert!(sends(&heard).is_empty(), "never passed on");

    one.uncarried(LinkId(2), 0, &mut out);
    assert_eq!(one.send(two, Vec::new(), &mut out), Err(SendToError::Closed { member: two }));
}

/// A content applied under one origin is neither applied nor passed on again under another, and
/// that other's window is marked (User Story 5; FR-010).
#[test]
fn a_content_is_applied_once_whoever_said_it() {
    let mut one = messages(1);
    let (two, three) = (neighbour(&mut one, 2), neighbour(&mut one, 3));
    let first = signed_in(GROUP, 9, 1, 1, b"value", Some(b"name"));
    let out = receive(&mut one, two, Message::Signed(first.clone()));
    assert_eq!(events(&out), vec![heard(&first)]);
    let second = signed_in(GROUP, 8, 1, 1, b"value", Some(b"name"));
    let out = receive(&mut one, three, Message::Signed(second.clone()));
    assert!(events(&out).is_empty() && bodies_to(&out).is_empty());
    receive(&mut one, two, Message::Signed(second));
    assert_eq!(one.refusals().repeated, 1, "the other origin's window was marked");
}

/// The member's own message, come back, is refused; a message of an earlier incarnation than its
/// origin's latest is refused (FR-006; the edge cases).
#[test]
fn own_and_earlier_messages_are_refused() {
    let mut one = messages(1);
    let two = neighbour(&mut one, 2);
    receive(&mut one, two, Message::Signed(signed(1, 1, b"mine")));
    assert_eq!(one.refusals().own, 1);
    receive(&mut one, two, Message::Signed(signed_in(GROUP, 9, 2, 1, b"x", None)));
    receive(&mut one, two, Message::Signed(signed_in(GROUP, 9, 1, 5, b"x", None)));
    assert_eq!(one.refusals().earlier, 1);
}

/// A message named and never given is asked of its announcer, then told lost (User Story 3,
/// scenario 3; FR-011, FR-015).
#[test]
fn a_message_no_announcer_gives_is_lost() {
    let mut one = messages(1);
    let two = neighbour(&mut one, 2);
    let name = Announcement::Range { origin: key(9), incarnation: 1, first: 1, last: 1 };
    let out = receive(&mut one, two, Message::Names(vec![name]));
    let want = Message::Want { origin: key(9), selector: Selector::Name { incarnation: 1, sequence: 1 }, graft: true };
    assert_eq!(sends(&out), vec![(two, want)]);
    let mut out = Vec::new();
    one.due(one.wake().unwrap(), &mut out);
    let lost = GroupEvent::Lost { origin: key(9), name: Some(Name { origin: key(9), incarnation: 1, sequence: 1 }), content: None };
    assert_eq!(events(&out), vec![lost]);
}

/// The sequences of the bodies asked for in `out`, by neighbour.
fn asked(out: &[Out]) -> Vec<(MemberKey, u64)> {
    sends(out)
        .into_iter()
        .filter_map(|(to, message)| match message {
            Message::Want { selector: Selector::Name { sequence, .. }, .. } => Some((to, sequence)),
            _ => None,
        })
        .collect()
}

/// At most the asks of *Limits* go to one neighbour at once; the others wait, with no deadline, and
/// go as requests end — a body that came, a neighbour that no longer keeps one (FR-011).
#[test]
fn requests_in_flight_to_one_neighbour_are_bounded() {
    let mut one = messages_with(1, Box::new(Everyone), None, Limits { asks: 2, ..Limits::default() });
    let two = neighbour(&mut one, 2);
    let names = Announcement::Range { origin: key(9), incarnation: 1, first: 1, last: 4 };
    let out = receive(&mut one, two, Message::Names(vec![names]));
    assert_eq!(asked(&out), vec![(two, 1), (two, 2)]);
    assert_eq!(one.tree.sizes().0, 4, "every wait kept");

    let mut out = receive(&mut one, two, Message::Signed(signed(9, 1, b"one")));
    one.unstall(0, &mut out);
    assert_eq!(asked(&out), vec![(two, 3)]);

    let gone = Message::Gone { origin: key(9), selector: Selector::Name { incarnation: 1, sequence: 2 } };
    let mut out = receive(&mut one, two, gone);
    one.unstall(0, &mut out);
    assert_eq!(asked(&out), vec![(two, 4)]);
    let lost = GroupEvent::Lost { origin: key(9), name: Some(Name { origin: key(9), incarnation: 1, sequence: 2 }), content: None };
    assert_eq!(events(&out), vec![lost]);
}

/// A neighbour that names again a body it was asked for — it could not send it then — is asked
/// again at the deadline, not given up (FR-011).
#[test]
fn a_body_named_back_is_asked_again() {
    let mut one = messages(1);
    let two = neighbour(&mut one, 2);
    let name = Announcement::Range { origin: key(9), incarnation: 1, first: 1, last: 1 };
    let out = receive(&mut one, two, Message::Names(vec![name.clone()]));
    assert_eq!(asked(&out), vec![(two, 1)]);
    let out = receive(&mut one, two, Message::Names(vec![name]));
    assert_eq!(asked(&out), vec![]);
    let mut out = Vec::new();
    one.due(one.wake().unwrap(), &mut out);
    assert_eq!(asked(&out), vec![(two, 1)]);
    assert_eq!(events(&out), vec![]);
}

/// A stalled wait is asked of a new announcer with room at once, and a wait whose link closes
/// stalls on the announcer left until its request ends.
#[test]
fn a_stalled_wait_is_asked_where_there_is_room() {
    let mut one = messages_with(1, Box::new(Everyone), None, Limits { asks: 1, ..Limits::default() });
    let two = neighbour(&mut one, 2);
    let three = neighbour(&mut one, 3);
    let names = Announcement::Range { origin: key(9), incarnation: 1, first: 1, last: 2 };
    let out = receive(&mut one, two, Message::Names(vec![names.clone()]));
    assert_eq!(asked(&out), vec![], "an eager neighbour may still push them");
    let mut out = Vec::new();
    one.due(one.wake().unwrap(), &mut out);
    assert_eq!(asked(&out), vec![(two, 1)], "the second waits for room");

    let out = receive(&mut one, three, Message::Names(vec![names]));
    assert_eq!(asked(&out), vec![(three, 2)]);

    let mut out = Vec::new();
    one.uncarried(LinkId(2), 0, &mut out);
    one.unstall(0, &mut out);
    assert_eq!(asked(&out), vec![], "the one announcer left has no room");
    let mut out = receive(&mut one, three, Message::Signed(signed(9, 2, b"two")));
    one.unstall(0, &mut out);
    assert_eq!(asked(&out), vec![(three, 1)]);
}
