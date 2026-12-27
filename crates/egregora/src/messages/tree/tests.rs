//! The tree of each origin (`specs/003-messages` FR-007 to FR-013; research R9 to R11, R13).

use alloc::collections::VecDeque;
use alloc::vec;
use std::collections::BTreeSet;

use super::*;

/// Member `n`.
fn key(n: u8) -> MemberKey {
    MemberKey([n; 32])
}

/// Message `sequence` of member `origin`'s incarnation 1, with a body of `size` bytes, unsigned —
/// the tree never checks a signature.
fn message(origin: u8, sequence: u64, size: usize) -> Arc<Signed> {
    let body = Arc::from(vec![0; size]);
    Arc::new(Signed { origin: key(origin), incarnation: 1, sequence, content: None, body, signature: [0; 64] })
}

/// The selector of message `sequence` of incarnation 1.
fn name(sequence: u64) -> Selector {
    Selector::Name { incarnation: 1, sequence }
}

/// The name of message `sequence` of `origin`'s incarnation 1.
fn range(origin: u8, sequence: u64) -> Announcement {
    Announcement::Range { origin: key(origin), incarnation: 1, first: sequence, last: sequence }
}

/// A tree with `peers` as neighbours, each on link `n`, under the default limits.
fn tree(peers: &[u8]) -> Tree {
    let mut tree = Tree::new(Limits::default());
    for peer in peers {
        tree.joined(key(*peer), LinkId(u64::from(*peer)));
    }
    tree
}

/// Each action's kind and addressee, in order.
fn shape(actions: &[Action]) -> Vec<(char, Option<MemberKey>)> {
    actions
        .iter()
        .map(|action| match action {
            Action::Body { to, .. } => ('b', Some(*to)),
            Action::Name { to, .. } => ('n', Some(*to)),
            Action::Want { to, .. } => ('w', Some(*to)),
            Action::Prune { to, .. } => ('p', Some(*to)),
            Action::Gone { to, .. } => ('g', Some(*to)),
            Action::Lost { .. } => ('l', None),
            Action::Refused(_) => ('r', None),
        })
        .collect()
}

/// A frame of one name from `from`, every origin known and nothing applied.
fn announce(tree: &mut Tree, from: u8, announcement: Announcement, now: u64) -> Vec<Action> {
    tree.announced(key(from), &[announcement], |_| true, |_, _| false, now)
}

/// A message applied goes as a body to the eager neighbours, never back where it came from; one
/// too large for eager pushing goes as a name.
#[test]
fn a_body_goes_to_the_tree_and_never_back() {
    let mut tree = tree(&[1, 2, 3]);
    let actions = tree.accepted(Some(key(1)), message(9, 1, 10), 0);
    assert_eq!(shape(&actions), vec![('b', Some(key(2))), ('b', Some(key(3)))]);
    assert_eq!(tree.standing(key(9)), (Some(key(1)), None), "the eager sender is the parent");
    let actions = tree.accepted(None, message(9, 2, 16 * 1024), 0);
    assert_eq!(shape(&actions), vec![('n', Some(key(1))), ('n', Some(key(2))), ('n', Some(key(3)))]);
}

/// A relayed path hears names only; a direct one under 16 KiB gets bodies.
#[test]
fn a_relayed_path_hears_names() {
    let mut tree = tree(&[1, 2]);
    tree.classed(key(2), PathClass::Relayed);
    let actions = tree.accepted(None, message(9, 1, 0), 0);
    assert_eq!(shape(&actions), vec![('b', Some(key(1))), ('n', Some(key(2)))]);
}

/// A copy that comes again prunes its link from that origin's tree alone, once.
#[test]
fn a_repeat_prunes_one_origins_edge_once() {
    let mut tree = tree(&[1, 2]);
    tree.accepted(Some(key(1)), message(9, 1, 0), 0);
    tree.accepted(Some(key(1)), message(8, 1, 0), 0);
    assert_eq!(shape(&tree.repeated(key(2), key(9))), vec![('p', Some(key(2)))]);
    assert!(tree.repeated(key(2), key(9)).is_empty());
    assert_eq!(tree.in_tree(key(2), key(9)), Some(false));
    assert_eq!(tree.in_tree(key(2), key(8)), Some(true));
    let actions = tree.accepted(None, message(9, 2, 0), 0);
    assert_eq!(shape(&actions), vec![('b', Some(key(1))), ('n', Some(key(2)))]);
    tree.pruned(key(1), key(9));
    assert_eq!(tree.standing(key(9)).0, None, "a pruned parent is the parent no more");
}

/// A request gets the body kept, and grafts the edge when asked; a body not kept is gone.
#[test]
fn a_request_gets_the_body_and_grafts() {
    let mut tree = tree(&[1, 2]);
    tree.accepted(None, message(9, 1, 0), 0);
    tree.repeated(key(2), key(9));
    let actions = tree.wanted(key(2), key(9), &name(1), true, 0);
    assert_eq!(shape(&actions), vec![('b', Some(key(2)))]);
    assert_eq!(tree.in_tree(key(2), key(9)), Some(true));
    let actions = tree.wanted(key(2), key(9), &name(5), false, 0);
    assert_eq!(actions, vec![Action::Gone { to: key(2), origin: key(9), selector: name(5) }]);
}

/// A name whose body does not come asks each announcer in turn, the cheapest first, then the
/// application hears it lost.
#[test]
fn a_missing_body_asks_each_announcer_then_is_lost() {
    let mut tree = tree(&[1, 2, 3]);
    tree.measured(key(1), 40);
    tree.measured(key(2), 10);
    tree.accepted(Some(key(3)), message(9, 1, 0), 0);
    for peer in [1, 2] {
        assert!(announce(&mut tree, peer, range(9, 2), 0).is_empty(), "the parent may still push");
    }
    assert_eq!(tree.wake(), Some(320), "8 × the first announcer's 40 ms");
    let actions = tree.due(320);
    assert_eq!(shape(&actions), vec![('w', Some(key(2)))]);
    assert_eq!(tree.wake(), Some(400), "8 × 10 ms after asking");
    assert_eq!(shape(&tree.due(400)), vec![('p', Some(key(2))), ('w', Some(key(1)))]);
    let actions = tree.due(1000);
    assert_eq!(actions.last(), Some(&Action::Lost { origin: key(9), selector: name(2) }));
    assert!(!tree.waits_for(key(9), &name(2)));
}

/// With no parent that can push, a name is asked for at once; the body ends the wait and confirms
/// the trial.
#[test]
fn with_no_parent_a_name_is_asked_at_once() {
    let mut tree = tree(&[1]);
    let actions = announce(&mut tree, 1, range(9, 1), 0);
    assert_eq!(actions, vec![Action::Want { to: key(1), origin: key(9), selector: name(1), graft: true }]);
    assert_eq!(tree.standing(key(9)), (None, Some(key(1))));
    tree.accepted(Some(key(1)), message(9, 1, 0), 5);
    assert_eq!(tree.standing(key(9)), (Some(key(1)), None));
    assert_eq!(tree.wake(), None);
}

/// The parent's link closing asks the cheapest other announcer at once.
#[test]
fn the_parents_link_closing_asks_at_once() {
    let mut tree = tree(&[1, 2, 3]);
    tree.accepted(Some(key(1)), message(9, 1, 0), 0);
    announce(&mut tree, 2, range(9, 2), 0);
    announce(&mut tree, 3, range(9, 2), 0);
    tree.measured(key(3), 5);
    let actions = tree.uncarried(LinkId(1), 10);
    assert_eq!(shape(&actions), vec![('w', Some(key(3)))]);
    tree.left(key(1));
}

/// An answer that the body is gone asks the next announcer at once; one from a neighbour not
/// asked changes nothing.
#[test]
fn gone_asks_the_next_at_once() {
    let mut tree = tree(&[1, 2]);
    announce(&mut tree, 1, range(9, 1), 0);
    announce(&mut tree, 2, range(9, 1), 0);
    assert_eq!(shape(&tree.due(1000)), vec![('w', Some(key(1)))], "each could push: asked at the deadline");
    assert!(tree.gone(key(2), key(9), &name(1), 1001).is_empty());
    let actions = tree.gone(key(1), key(9), &name(1), 1001);
    assert_eq!(shape(&actions), vec![('p', Some(key(1))), ('w', Some(key(2)))]);
}

/// A neighbour that leaves is asked for nothing.
#[test]
fn a_neighbour_that_leaves_is_not_asked() {
    let mut tree = tree(&[1, 2]);
    tree.accepted(Some(key(2)), message(9, 1, 0), 0);
    announce(&mut tree, 1, range(9, 2), 0);
    assert_eq!(tree.left(key(1)), Some(0));
    assert_eq!(tree.due(1000), vec![Action::Lost { origin: key(9), selector: name(2) }]);
}

/// A frame that would open more waits than are free is refused whole; names of what is applied,
/// kept, or of an origin the judge refused open nothing.
#[test]
fn a_frame_past_the_waits_is_refused_whole() {
    let mut tree = Tree::new(Limits { waits: 64, ..Limits::default() });
    tree.joined(key(1), LinkId(1));
    let wide = Announcement::Range { origin: key(9), incarnation: 1, first: 1, last: 65 };
    let actions = tree.announced(key(1), &[wide], |_| true, |_, _| false, 0);
    assert_eq!(actions, vec![Action::Refused(Refusal::Waits)]);
    assert_eq!(tree.sizes(), (0, 0));
    let fits = Announcement::Range { origin: key(9), incarnation: 1, first: 1, last: 64 };
    tree.announced(key(1), std::slice::from_ref(&fits), |_| true, |_, selector| *selector == name(3), 0);
    assert_eq!(tree.sizes(), (63, 0));
    assert!(!tree.waits_for(key(9), &name(3)));
    tree.announced(key(1), &[range(7, 1)], |origin| origin != key(7), |_, _| false, 0);
    assert!(!tree.waits_for(key(7), &name(1)));
}

/// Bodies kept leave by age, by count and by bytes; a request after that is gone.
#[test]
fn bodies_kept_leave_by_age_count_and_bytes() {
    let mut tree = Tree::new(Limits { kept: 2, keep_ms: 1000, ..Limits::default() });
    tree.joined(key(1), LinkId(1));
    for sequence in 1..=3 {
        tree.accepted(None, message(9, sequence, 0), 0);
    }
    assert_eq!(tree.sizes().1, 2, "the oldest left by count");
    assert_eq!(shape(&tree.wanted(key(1), key(9), &name(1), false, 0)), vec![('g', Some(key(1)))]);
    assert_eq!(shape(&tree.wanted(key(1), key(9), &name(3), false, 999)), vec![('b', Some(key(1)))]);
    assert_eq!(shape(&tree.wanted(key(1), key(9), &name(3), false, 1000)), vec![('g', Some(key(1)))]);
    let mut tree = Tree::new(Limits { kept_bytes: 3000, ..Limits::default() });
    tree.joined(key(1), LinkId(1));
    tree.accepted(None, message(9, 1, 1000), 0);
    tree.accepted(None, message(9, 2, 1000), 0);
    assert_eq!(tree.sizes().1, 2);
    tree.accepted(None, message(9, 3, 1000), 0);
    assert_eq!(tree.sizes().1, 2, "the oldest left by bytes");
    let actions = tree.accepted(None, message(9, 4, 4000), 0);
    assert_eq!(shape(&actions), vec![('b', Some(key(1)))], "a body larger than the bytes is pushed, not kept");
    assert_eq!(tree.sizes().1, 2);
}

/// Idle trees are forgotten oldest first; with every tree holding a body, a new origin is refused.
#[test]
fn idle_trees_are_forgotten_oldest_first() {
    let mut tree = Tree::new(Limits { origins: 64, kept: 0, ..Limits::default() });
    tree.joined(key(1), LinkId(1));
    for origin in 10..74 {
        tree.accepted(None, message(origin, 1, 0), 0);
    }
    tree.repeated(key(1), key(10));
    tree.accepted(None, message(80, 1, 0), 0);
    assert_eq!(tree.in_tree(key(1), key(10)), Some(true), "the oldest tree was forgotten, and starts again eager");
    let mut tree = Tree::new(Limits { origins: 64, ..Limits::default() });
    tree.joined(key(1), LinkId(1));
    for origin in 10..74 {
        tree.accepted(None, message(origin, 1, 0), 0);
    }
    assert_eq!(tree.accepted(None, message(80, 1, 0), 0), vec![Action::Refused(Refusal::Trees)]);
}

/// A content name's wait is settled by any origin's body of that content, once.
#[test]
fn a_content_is_settled_by_any_origin() {
    let mut tree = tree(&[1, 2]);
    let content = Content::new(b"c").unwrap();
    announce(&mut tree, 1, Announcement::Content { origin: key(9), content: content.clone() }, 0);
    assert!(tree.waits_for(key(9), &Selector::Content(content.clone())));
    assert_eq!(shape(&tree.due(1000)), vec![('w', Some(key(1)))]);
    let mut other = (*message(8, 1, 0)).clone();
    other.content = Some(content.clone());
    let actions = tree.accepted(Some(key(2)), Arc::new(other), 1);
    assert!(!tree.waits_for(key(9), &Selector::Content(content)));
    assert!(shape(&actions).contains(&('p', Some(key(1)))), "the trial on the other tree is cancelled");
    assert!(!shape(&actions).contains(&('b', Some(key(1)))), "a neighbour that named the content does not get it");
}

/// A neighbour's greater incarnation ends the waits for its older messages.
#[test]
fn a_greater_incarnation_ends_older_waits() {
    let mut tree = tree(&[1, 2]);
    tree.born(key(1), 1);
    tree.accepted(Some(key(2)), message(1, 1, 0), 0);
    announce(&mut tree, 2, range(1, 2), 0);
    tree.born(key(1), 2);
    assert!(!tree.waits_for(key(1), &name(2)));
}

/// Members on a ring, each also linked three places on, passing what the tree asks.
struct Ring {
    trees: Vec<Tree>,
    applied: Vec<BTreeSet<(MemberKey, Selector)>>,
    queue: VecDeque<(usize, usize, Action)>,
    losing: Option<(usize, usize)>,
    bodies: usize,
    lost: usize,
}

impl Ring {
    /// `size` members, member `n` keyed `n + 1`, linked on link `min × 1000 + max`.
    fn new(size: usize) -> Ring {
        let mut trees: Vec<Tree> = (0..size).map(|_| Tree::new(Limits::default())).collect();
        for member in 0..size {
            for other in [(member + 1) % size, (member + 3) % size] {
                let link = LinkId((member.min(other) * 1000 + member.max(other)) as u64);
                trees[member].joined(Ring::key(other), link);
                trees[other].joined(Ring::key(member), link);
            }
        }
        Ring { trees, applied: vec![BTreeSet::new(); size], queue: VecDeque::new(), losing: None, bodies: 0, lost: 0 }
    }

    fn key(member: usize) -> MemberKey {
        key(member as u8 + 1)
    }

    fn member(key: MemberKey) -> usize {
        usize::from(key.0[0]) - 1
    }

    fn send(&mut self, from: usize, actions: Vec<Action>) {
        for action in actions {
            match &action {
                Action::Body { to, .. } | Action::Name { to, .. } | Action::Want { to, .. } | Action::Prune { to, .. } => {
                    self.queue.push_back((from, Ring::member(*to), action.clone()));
                }
                Action::Lost { .. } => self.lost += 1,
                Action::Gone { .. } => {}
                Action::Refused(refusal) => panic!("refused: {refusal:?}"),
            }
        }
    }

    fn publish(&mut self, member: usize, message: Arc<Signed>, now: u64) {
        self.applied[member].insert((message.origin, selector_of(&message)));
        let actions = self.trees[member].accepted(None, message, now);
        self.send(member, actions);
    }

    fn run(&mut self, now: u64) {
        while let Some((from, to, action)) = self.queue.pop_front() {
            let sender = Ring::key(from);
            let actions = match action {
                Action::Body { .. } if self.losing == Some((from, to)) => Vec::new(),
                Action::Body { message, .. } => {
                    self.bodies += 1;
                    if self.applied[to].insert((message.origin, selector_of(&message))) {
                        self.trees[to].accepted(Some(sender), message, now)
                    } else {
                        self.trees[to].repeated(sender, message.origin)
                    }
                }
                Action::Name { announcement, .. } => {
                    let applied = &self.applied[to];
                    self.trees[to].announced(sender, &[announcement], |_| true, |origin, selector| applied.contains(&(origin, selector.clone())), now)
                }
                Action::Want { origin, selector, graft, .. } => self.trees[to].wanted(sender, origin, &selector, graft, now),
                Action::Prune { origin, .. } => {
                    self.trees[to].pruned(sender, origin);
                    Vec::new()
                }
                _ => Vec::new(),
            };
            self.send(to, actions);
        }
    }

    fn tick(&mut self, now: u64) {
        for member in 0..self.trees.len() {
            let actions = self.trees[member].due(now);
            self.send(member, actions);
        }
        self.run(now);
    }

    fn everyone_has(&self, origin: MemberKey, sequence: u64) -> bool {
        self.applied.iter().all(|applied| applied.contains(&(origin, name(sequence))))
    }
}

/// The first message prunes the ring to a spanning tree: each next one crosses each link of the
/// tree once (`specs/003-messages` SC-001).
#[test]
fn the_first_message_prunes_the_ring_to_a_spanning_tree() {
    let size = 12;
    let mut ring = Ring::new(size);
    ring.publish(0, message(1, 1, 0), 0);
    ring.run(0);
    assert!(ring.everyone_has(key(1), 1));
    assert!(ring.bodies > size - 1, "the first message crosses links outside the tree");
    for (member, sequence) in [(0, 2), (5, 2), (11, 2)] {
        let origin = member as u8 + 1;
        if member != 0 {
            ring.publish(member, message(origin, 1, 0), 0);
            ring.run(0);
        }
        ring.bodies = 0;
        ring.publish(member, message(origin, sequence, 0), 0);
        ring.run(0);
        assert!(ring.everyone_has(key(origin), sequence));
        assert_eq!(ring.bodies, size - 1, "a message of member {member} crosses each link of its tree once");
    }
    ring.tick(1000);
    assert_eq!(ring.lost, 0);
}

/// A body lost on a link of the tree comes from an announcer once its deadline passes.
#[test]
fn a_body_lost_on_the_tree_comes_from_an_announcer() {
    let mut ring = Ring::new(12);
    ring.publish(0, message(1, 1, 0), 0);
    ring.run(0);
    ring.losing = Some((0, 1));
    ring.publish(0, message(1, 2, 0), 0);
    ring.run(0);
    assert!(!ring.applied[1].contains(&(key(1), name(2))));
    ring.tick(1000);
    assert!(ring.everyone_has(key(1), 2), "asked of an announcer at the deadline");
    assert_eq!(ring.lost, 0);
}
