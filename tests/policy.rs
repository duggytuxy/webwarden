#![forbid(unsafe_code)]

use std::sync::Barrier;
use std::thread;
use wardencore::{Broker, Destination::*, Mode::*, Origin::*, UpdateError::*, Verdict::*};

const BASE: &[u8] = b"tracker\n";
const EXTENDED: &[u8] = b"tracker\nbeacon\n";

#[test]
fn no_valid_snapshot_holds_every_request_even_during_a_pause() {
    let broker = Broker::default();
    let doc = broker.commit(1, Journal, Regular, 0);
    assert!(broker.pause(1, &doc, true));
    assert_eq!(broker.install(0, BASE), Err(StaleRevision));
    assert_eq!(broker.install(1, b""), Err(InvalidRules));
    for destination in [Media, Manual, Tracker, Beacon] {
        let decision = broker.decide(1, &doc, destination);
        assert_eq!((decision.revision, decision.verdict), (None, Hold));
        assert!(!decision.allows());
    }
}

#[test]
fn decide_every_hop_and_keep_manual_blocks_during_a_pause() {
    let broker = Broker::default();
    let doc = broker.commit(1, Studio, Private, 42);
    broker.install(1, BASE).unwrap();
    assert!(broker.decide(1, &doc, Media).allows());
    assert!(broker.decide(1, &doc, Beacon).allows());
    assert!(!broker.decide(1, &doc, Tracker).allows());
    assert!(broker.pause(1, &doc, true));
    broker.install(2, EXTENDED).unwrap();
    for destination in [Tracker, Beacon] {
        let decision = broker.decide(1, &doc, destination);
        assert_eq!(decision.verdict, Paused);
        assert!(decision.allows());
    }
    assert_eq!(broker.decide(1, &doc, Media).verdict, Allow);
    let manual = broker.decide(1, &doc, Manual);
    assert_eq!(manual.verdict, BlockManual);
    assert!(!manual.allows());
    assert!(broker.pause(1, &doc, false));
    assert_eq!(broker.decide(1, &doc, Beacon).verdict, BlockTracker);
}

#[test]
fn foreign_handles_cannot_read_pause_or_close_another_tab() {
    let broker = Broker::default();
    broker.install(1, BASE).unwrap();
    let first = broker.commit(1, Journal, Regular, 0);
    let second = broker.commit(2, Journal, Regular, 0);
    let foreign = Broker::default().commit(2, Journal, Regular, 0);
    assert!(broker.pause(1, &first, true));
    for handle in [&first, &foreign] {
        let decision = broker.decide(2, handle, Media);
        assert_eq!(
            (decision.revision, decision.verdict),
            (None, InvalidContext)
        );
        assert!(!decision.allows());
        assert!(!broker.pause(2, handle, true));
        assert!(!broker.close(2, handle));
    }
    assert_eq!(broker.decide(2, &second, Tracker).verdict, BlockTracker);
}

#[test]
fn reload_retires_the_handle_and_close_retires_the_pause() {
    let broker = Broker::default();
    broker.install(1, BASE).unwrap();
    let old = broker.commit(1, Journal, Private, 1);
    assert!(broker.pause(1, &old, true));
    let current = broker.commit(1, Journal, Private, 1);
    assert!(!broker.pause(1, &old, false));
    assert!(!broker.close(1, &old));
    assert_eq!(broker.decide(1, &old, Media).verdict, InvalidContext);
    assert_eq!(broker.decide(1, &current, Tracker).verdict, Paused);
    assert!(broker.close(1, &current));
    assert!(!broker.close(1, &current));
    let reused = broker.commit(1, Journal, Private, 1);
    assert_eq!(broker.decide(1, &current, Media).verdict, InvalidContext);
    assert_eq!(broker.decide(1, &reused, Tracker).verdict, BlockTracker);
}

#[test]
fn changing_even_one_scope_field_clears_the_pause_in_both_directions() {
    let broker = Broker::default();
    broker.install(1, BASE).unwrap();
    for (origin, mode, container) in [
        (Studio, Regular, 0),
        (Journal, Private, 0),
        (Journal, Regular, 1),
    ] {
        let start = broker.commit(1, Journal, Regular, 0);
        assert!(broker.pause(1, &start, true));
        let changed = broker.commit(1, origin, mode, container);
        assert_eq!(broker.decide(1, &changed, Tracker).verdict, BlockTracker);
        assert!(!broker.pause(1, &start, true));
        assert!(broker.pause(1, &changed, true));
        let back = broker.commit(1, Journal, Regular, 0);
        assert_eq!(broker.decide(1, &back, Tracker).verdict, BlockTracker);
    }
}

#[test]
fn malformed_and_stale_updates_preserve_the_last_good_snapshot() {
    let broker = Broker::default();
    let doc = broker.commit(1, Journal, Regular, 0);
    broker.install(3, EXTENDED).unwrap();
    let original = broker.decide(1, &doc, Beacon);
    assert_eq!(
        (original.revision, original.verdict),
        (Some(3), BlockTracker)
    );
    for bad in [
        &b""[..],
        b"tracker",
        b"tracker\nbea",
        b"tracker\ntracker\n",
        b"beacon\n",
        b"tracker\r\n",
        b"tracker\n\0",
        b"tracker\n\xff",
        &[b'x'; 65_536],
    ] {
        assert_eq!(broker.install(4, bad), Err(InvalidRules));
        assert_eq!(broker.decide(1, &doc, Beacon), original);
    }
    for stale in [0, 1, 2, 3] {
        assert_eq!(broker.install(stale, BASE), Err(StaleRevision));
        assert_eq!(broker.decide(1, &doc, Beacon), original);
    }
    broker.install(4, BASE).unwrap();
    assert!(broker.decide(1, &doc, Beacon).allows());
}

#[test]
fn competing_writers_cannot_publish_the_same_revision_twice() {
    let broker = Broker::default();
    let doc = broker.commit(1, Journal, Regular, 0);
    broker.install(1, BASE).unwrap();
    let start = Barrier::new(2);
    let publish = |rules| {
        start.wait();
        broker.install(2, rules)
    };
    thread::scope(|scope| {
        let writer = scope.spawn(|| publish(BASE));
        let extended = publish(EXTENDED);
        let expected = match (writer.join().unwrap(), extended) {
            (Ok(()), Err(StaleRevision)) => Allow,
            (Err(StaleRevision), Ok(())) => BlockTracker,
            unexpected => panic!("invalid publication results {unexpected:?}"),
        };
        let observed = broker.decide(1, &doc, Beacon);
        assert_eq!((observed.revision, observed.verdict), (Some(2), expected));
    });
}

#[test]
fn concurrent_reads_observe_the_rule_and_revision_from_one_snapshot() {
    let broker = Broker::default();
    let doc = broker.commit(1, Journal, Regular, 0);
    broker.install(1, BASE).unwrap();
    let phase = Barrier::new(4);
    thread::scope(|scope| {
        for _ in 0..3 {
            scope.spawn(|| {
                let initial = broker.decide(1, &doc, Beacon);
                phase.wait();
                phase.wait();
                assert_eq!((initial.revision, initial.verdict), (Some(1), Allow));
                let mut last_revision = 2;
                for _ in 0..4096 {
                    let decision = broker.decide(1, &doc, Beacon);
                    let revision = decision.revision.unwrap();
                    assert!(revision >= last_revision);
                    last_revision = revision;
                    let expected = if revision % 2 == 0 {
                        BlockTracker
                    } else {
                        Allow
                    };
                    assert_eq!(decision.verdict, expected);
                    assert!(broker.decide(1, &doc, Media).allows());
                    assert!(!broker.decide(1, &doc, Tracker).allows());
                }
            });
        }
        // Every reader samples the initial policy before the first change,
        // then reads at least one newer policy regardless of scheduling.
        phase.wait();
        let update = broker.install(2, EXTENDED);
        phase.wait();
        update.unwrap();
        for revision in 3..=4096 {
            let rules = if revision % 2 == 0 { EXTENDED } else { BASE };
            broker.install(revision, rules).unwrap();
        }
    });
    assert_eq!(broker.decide(1, &doc, Beacon).revision, Some(4096));
}
