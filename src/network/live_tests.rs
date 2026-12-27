//! Controlled exchanges. The native fixture separately observes real sockets.
use super::*;
use crate::{Destination::*, Level, Mode, Origin, Scope as SettingScope, UpdateError, Verdict};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, SyncSender};
use std::time::{Duration, Instant};

const WAIT: Duration = Duration::from_secs(3);
const TICK: Duration = Duration::from_millis(1);
type Reply = Result<Response, &'static str>;

#[derive(Clone)]
struct Gate(SyncSender<(Destination, u32, SyncSender<Reply>)>);

impl Transport for Gate {
    type Error = &'static str;

    fn exchange(&mut self, _: Destination, _: u32) -> Reply {
        panic!("Live exchanges require a permit")
    }
}

impl LiveTransport for Gate {
    fn exchange_live(&mut self, target: Destination, id: u32, permit: &Permit) -> Reply {
        permit.check().map_err(|_| "revoked")?;
        let (send, receive) = mpsc::sync_channel(1);
        self.0.try_send((target, id, send)).map_err(|_| "queue")?;
        let start = Instant::now();
        while start.elapsed() < WAIT {
            match receive.recv_timeout(TICK) {
                Ok(reply) => return reply,
                Err(RecvTimeoutError::Disconnected) => return Err("disconnected"),
                Err(RecvTimeoutError::Timeout) => permit.check().map_err(|_| "shutdown")?,
            }
        }
        Err("deadline")
    }
}

type Service = NetworkService<Gate>;
type Calls = Receiver<(Destination, u32, SyncSender<Reply>)>;

fn setup() -> (Service, Document, Calls) {
    let (send, calls) = mpsc::sync_channel(MAX_IN_FLIGHT);
    let mut service = NetworkService::new(Gate(send));
    let doc = service.commit(1, Origin::Journal, Mode::Regular, 0);
    (service, doc, calls)
}

fn next(calls: &Calls, expected: Destination, sequence: u32) -> SyncSender<Reply> {
    let (target, id, reply) = calls.recv_timeout(WAIT).unwrap();
    assert_eq!((target, id), (expected, sequence));
    reply
}

fn finish(service: &mut Service, request: &Request) -> Result<Dispatch, LiveError<&'static str>> {
    let start = Instant::now();
    loop {
        if let Some(result) = service.poll(request)? {
            return Ok(result);
        }
        assert!(start.elapsed() < WAIT);
        thread::sleep(TICK);
    }
}

fn wait_for_workers(service: &Service) {
    let start = Instant::now();
    while service.jobs.iter().any(|job| !job.worker.is_finished()) {
        assert!(start.elapsed() < WAIT);
        thread::sleep(TICK);
    }
}

#[test]
fn revocation_drains_admitted_io_and_blocks_another_operation() {
    let permit = Arc::new(Permit::new());
    permit.check().unwrap();
    let admitted = permit.begin_io().unwrap();
    let other = permit.clone();
    let revoke = thread::spawn(move || other.revoke());
    // Model a syscall that has started but has not yet returned.
    let start = Instant::now();
    while permit.check().is_ok() {
        assert!(start.elapsed() < WAIT);
        thread::yield_now();
    }
    assert!(!revoke.is_finished());
    drop(admitted);
    assert!(revoke.join().unwrap());
    assert_eq!(
        permit.begin_io().err().unwrap().kind(),
        io::ErrorKind::ConnectionAborted
    );
    assert!(!permit.revoke());
}

#[test]
fn io_timeout_allows_a_fresh_check_but_prior_revocation_aborts_the_wait() {
    let permit = Permit::new();
    permit.wait_for_io(TICK).unwrap();
    drop(permit.begin_io().unwrap());
    assert!(permit.revoke());
    assert_eq!(
        permit.wait_for_io(TICK).unwrap_err().kind(),
        io::ErrorKind::ConnectionAborted
    );
}

#[test]
fn revocation_wakes_a_pending_io_wait() {
    let permit = Arc::new(Permit::new());
    let other = permit.clone();
    let (ready, waiting) = mpsc::sync_channel(1);
    let (send, receive) = mpsc::sync_channel(1);
    let worker = thread::spawn(move || {
        let slot = other.active_socket().unwrap();
        ready.try_send(()).unwrap();
        let result = other.wait_while_active(slot, WAIT * 4);
        send.try_send(result).unwrap();
    });
    waiting.recv_timeout(WAIT).unwrap();
    // The waiter holds the lock from the signal until it enters the wait.
    drop(permit.socket.lock().unwrap());
    assert!(permit.revoke());
    assert_eq!(
        receive.recv_timeout(WAIT).unwrap().unwrap_err().kind(),
        io::ErrorKind::ConnectionAborted
    );
    worker.join().unwrap();
}

#[test]
fn a_poisoned_io_gate_fails_closed_and_can_still_be_revoked() {
    let permit = Permit::new();
    let failure = std::panic::catch_unwind(|| {
        let _admitted = permit.begin_io().unwrap();
        panic!("Simulated transport failure");
    });
    assert!(failure.is_err());
    assert!(permit.check().is_err());
    assert!(permit.begin_io().is_err());
    assert!(permit.wait_for_io(TICK).is_err());
    assert!(permit.revoke());
}

#[test]
fn preflight_denies_without_spawning_or_touching_transport() {
    let (mut service, doc, calls) = setup();
    let denial = |service: &mut Service, target, verdict| {
        let Err(StartError::Denied(result)) = service.start(1, &doc, target, 1) else {
            panic!("Expected a preflight denial")
        };
        assert_eq!((result.attempts, result.decision.verdict), (0, verdict));
        assert!(service.jobs.is_empty());
    };
    denial(&mut service, Media, Verdict::Hold);
    service.install(1, b"tracker\n").unwrap();
    denial(&mut service, Tracker, Verdict::BlockTracker);
    assert!(service.pause(1, &doc, true));
    denial(&mut service, Manual, Verdict::BlockManual);
    assert!(service.close(1, &doc));
    denial(&mut service, Media, Verdict::InvalidContext);
    assert!(calls.try_recv().is_err());
}

#[test]
fn tab_changes_interrupt_only_the_live_document() {
    let (mut service, doc, calls) = setup();
    service.install(1, b"tracker\n").unwrap();
    let sibling = service.commit(2, Origin::Journal, Mode::Regular, 0);
    let other = service.start(2, &sibling, Media, 9).unwrap();
    let unblock = next(&calls, Media, 9);
    let old = service.start(1, &doc, Media, 9).unwrap();
    let _old = next(&calls, Media, 9);
    assert_eq!(service.poll(&old), Ok(None));
    let replacement = service.commit(1, Origin::Journal, Mode::Private, 3);
    assert_eq!(finish(&mut service, &old), Err(LiveError::Cancelled));
    let live = service.start(1, &replacement, Media, 9).unwrap();
    let _live = next(&calls, Media, 9);
    assert!(!service.pause(1, &doc, true));
    assert!(!service.close(1, &doc));
    assert!(!service.cancel(&old));
    assert!(service.pause(1, &replacement, false));
    assert!(live.0.permit.check().is_ok());
    assert!(service.pause(1, &replacement, true));
    assert_eq!(finish(&mut service, &live), Err(LiveError::Cancelled));
    let paused = service.start(1, &replacement, Tracker, 9).unwrap();
    let _paused = next(&calls, Tracker, 9);
    assert!(service.pause(1, &replacement, true));
    assert!(paused.0.permit.check().is_ok());
    assert!(service.close(1, &replacement));
    assert_eq!(finish(&mut service, &paused), Err(LiveError::Cancelled));
    unblock.send(Ok(Response::Delivered)).unwrap();
    assert_eq!(
        finish(&mut service, &other).unwrap().decision.verdict,
        Verdict::Allow
    );
}

#[test]
fn ending_a_site_pause_revokes_pending_and_ready_results_only_for_affected_tabs() {
    let (mut service, doc, calls) = setup();
    service.install(1, b"tracker\n").unwrap();
    let sibling = service.commit(2, Origin::Journal, Mode::Regular, 0);
    let pinned = service.commit(3, Origin::Journal, Mode::Regular, 0);
    let studio = service.commit(4, Origin::Studio, Mode::Regular, 0);
    let private = service.commit(5, Origin::Journal, Mode::Private, 0);
    let separate = service.commit(6, Origin::Journal, Mode::Regular, 1);
    assert!(service.configure(1, &doc, SettingScope::Site, Some(Level::Pause)));
    let ready = service.start(2, &sibling, Media, 1).unwrap();
    next(&calls, Media, 1)
        .send(Ok(Response::Delivered))
        .unwrap();
    wait_for_workers(&service);
    let first = service.start(1, &doc, Tracker, 2).unwrap();
    let _first = next(&calls, Tracker, 2);
    let second = service.start(2, &sibling, Tracker, 3).unwrap();
    let _second = next(&calls, Tracker, 3);
    let unaffected =
        [(3, &pinned), (4, &studio), (5, &private), (6, &separate)].map(|(tab, handle)| {
            (
                service.start(tab, handle, Media, 4).unwrap(),
                next(&calls, Media, 4),
            )
        });

    assert!(service.settings(1, &sibling).is_none());
    assert!(!service.configure(1, &sibling, SettingScope::Site, None));
    assert!(service.configure(2, &sibling, SettingScope::Site, Some(Level::Pause)));
    assert!(service.pause(3, &pinned, true));
    assert_eq!(
        service.settings(3, &pinned).unwrap().source,
        SettingScope::Tab
    );
    assert!([&first, &second, &ready]
        .iter()
        .all(|r| r.0.permit.check().is_ok()));
    assert!(service.configure(1, &doc, SettingScope::Site, None));
    for request in [first, second, ready] {
        assert_eq!(finish(&mut service, &request), Err(LiveError::Cancelled));
    }
    assert!(matches!(
        service.start(2, &sibling, Tracker, 5),
        Err(StartError::Denied(_))
    ));
    for (request, reply) in unaffected {
        reply.send(Ok(Response::Delivered)).unwrap();
        assert_eq!(
            finish(&mut service, &request).unwrap().decision.verdict,
            Verdict::Allow
        );
    }
}

#[test]
fn broader_changes_only_interrupt_tabs_inheriting_the_new_level() {
    for scope in [SettingScope::Container, SettingScope::Profile] {
        let (mut service, doc, calls) = setup();
        service.install(1, b"tracker\n").unwrap();
        let studio = service.commit(2, Origin::Studio, Mode::Regular, 0);
        let other = service.commit(3, Origin::Studio, Mode::Regular, 1);
        let pinned = service.commit(4, Origin::Studio, Mode::Regular, 2);
        let private = service.commit(5, Origin::Studio, Mode::Private, 0);
        assert!(service.configure(1, &doc, SettingScope::Site, Some(Level::Balanced)));
        assert!(service.configure(4, &pinned, SettingScope::Container, Some(Level::Balanced)));
        let requests = [
            (1, &doc, false),
            (2, &studio, true),
            (3, &other, scope == SettingScope::Profile),
            (4, &pinned, false),
            (5, &private, false),
        ]
        .map(|(tab, handle, changes)| {
            let request = service.start(tab, handle, Media, 1).unwrap();
            (request, next(&calls, Media, 1), changes)
        });
        assert!(!service.configure(1, &doc, scope, Some(Level::Pause)));
        assert!(requests.iter().all(|(r, _, _)| r.0.permit.check().is_ok()));
        assert!(service.configure(1, &doc, scope, Some(Level::Enhanced)));
        for (request, _, changes) in &requests {
            assert_eq!(request.0.permit.check().is_err(), *changes);
        }
        // Resetting cannot restore the authority of an older job.
        assert!(service.configure(1, &doc, scope, None));
        for (request, reply, changes) in requests {
            if changes {
                assert_eq!(finish(&mut service, &request), Err(LiveError::Cancelled));
            } else {
                reply.send(Ok(Response::Delivered)).unwrap();
                assert_eq!(
                    finish(&mut service, &request).unwrap().decision.verdict,
                    Verdict::Allow
                );
            }
        }
    }
}

#[test]
fn configuration_drains_admitted_io_before_publication_without_a_policy_lock() {
    let (mut service, doc, calls) = setup();
    service.install(1, b"tracker\n").unwrap();
    let request = service.start(1, &doc, Media, 1).unwrap();
    let _pending = next(&calls, Media, 1);
    let broker = service.broker.clone();
    thread::scope(|threads| {
        let admitted = request.0.permit.begin_io().unwrap();
        let update = threads
            .spawn(|| service.configure(1, &doc, SettingScope::Profile, Some(Level::Essential)));
        let start = Instant::now();
        while request.0.permit.check().is_ok() {
            assert!(start.elapsed() < WAIT);
            thread::yield_now();
        }
        assert!(!update.is_finished());
        assert!(broker.state.try_write().is_ok());
        assert_eq!(broker.settings(1, &doc).unwrap().level, Level::Balanced);
        drop(admitted);
        assert!(update.join().unwrap());
    });
    assert_eq!(service.settings(1, &doc).unwrap().level, Level::Essential);
    assert_eq!(finish(&mut service, &request), Err(LiveError::Cancelled));
}

#[test]
fn policy_activation_interrupts_live_and_completed_work_but_bad_updates_do_not() {
    let (mut service, doc, calls) = setup();
    service.install(1, b"tracker\n").unwrap();
    let ready = service.start(1, &doc, Beacon, 1).unwrap();
    next(&calls, Beacon, 1)
        .send(Ok(Response::Delivered))
        .unwrap();
    wait_for_workers(&service);
    let waiting = service.start(1, &doc, Media, 2).unwrap();
    let _pending = next(&calls, Media, 2);
    assert_eq!(
        service.install(2, b"tracker\nbeac"),
        Err(UpdateError::InvalidRules)
    );
    assert_eq!(
        service.install(1, b"tracker\n"),
        Err(UpdateError::StaleRevision)
    );
    assert!(waiting.0.permit.check().is_ok() && ready.0.permit.check().is_ok());
    service.install(2, b"tracker\nbeacon\n").unwrap();
    for request in [waiting, ready] {
        assert_eq!(finish(&mut service, &request), Err(LiveError::Cancelled));
    }
    assert!(matches!(
        service.start(1, &doc, Beacon, 1),
        Err(StartError::Denied(_))
    ));
}

#[test]
fn prepared_update_cannot_rollback_a_newer_publication() {
    let broker = Broker::default();
    let doc = broker.commit(1, Origin::Journal, Mode::Regular, 0);
    let candidate = broker.prepare(1, b"tracker\n").unwrap();
    broker.install(2, b"tracker\nbeacon\n").unwrap();
    assert_eq!(broker.publish(candidate), Err(UpdateError::StaleRevision));
    let decision = broker.decide(1, &doc, Beacon);
    assert_eq!(decision.revision, Some(2));
    assert_eq!(decision.verdict, Verdict::BlockTracker);
}

#[test]
fn a_new_policy_cannot_grant_an_old_worker_a_fresh_hop() {
    let (mut service, doc, calls) = setup();
    service.install(2, b"tracker\n").unwrap();
    // A worker carrying an obsolete revision cannot rely on its permit alone.
    let old = Arc::new(Scope {
        tab: 1,
        document: doc,
        revision: Some(1),
        permit: Permit::new(),
    });
    let result = perform(
        service.transport.clone(),
        service.broker.clone(),
        old,
        Beacon,
        1,
    );
    assert_eq!(result, Err(LiveError::Cancelled));
    assert!(calls.try_recv().is_err());
}

#[test]
fn renderer_exit_cancels_even_ready_results_and_foreign_handles_cannot_consume_them() {
    let (mut service, doc, calls) = setup();
    service.install(1, b"tracker\n").unwrap();
    let ready = service.start(1, &doc, Media, 1).unwrap();
    next(&calls, Media, 1)
        .send(Ok(Response::Delivered))
        .unwrap();
    wait_for_workers(&service);
    let (mut foreign, _, _) = setup();
    assert!(!foreign.cancel(&ready));
    assert_eq!(foreign.poll(&ready), Err(LiveError::Unknown));
    assert!(service.cancel(&ready));
    assert!(!service.cancel(&ready));
    assert_eq!(finish(&mut service, &ready), Err(LiveError::Cancelled));
    assert_eq!(service.poll(&ready), Err(LiveError::Unknown));
}

#[test]
fn redirect_rechecks_manual_block_and_errors_are_terminal() {
    let (mut service, doc, calls) = setup();
    service.install(1, b"tracker\n").unwrap();
    assert!(service.pause(1, &doc, true));
    let request = service.start(1, &doc, Media, 7).unwrap();
    next(&calls, Media, 7)
        .send(Ok(Response::Redirect(Tracker)))
        .unwrap();
    next(&calls, Tracker, 7)
        .send(Ok(Response::Redirect(Manual)))
        .unwrap();
    let denied = finish(&mut service, &request).unwrap();
    assert_eq!(
        (denied.attempts, denied.decision.verdict),
        (2, Verdict::BlockManual)
    );
    let request = service.start(1, &doc, Media, 8).unwrap();
    next(&calls, Media, 8).send(Err("TLS")).unwrap();
    assert_eq!(
        finish(&mut service, &request),
        Err(LiveError::Dispatch(DispatchError::Transport("TLS")))
    );
    assert!(calls.try_recv().is_err());
}

#[test]
fn admission_is_bounded_until_join_and_drop_cancels_and_joins() {
    let (mut service, doc, calls) = setup();
    service.install(1, b"tracker\n").unwrap();
    let mut pending = Vec::new();
    for _ in 0..MAX_IN_FLIGHT {
        pending.push((
            service.start(1, &doc, Media, 1).unwrap(),
            next(&calls, Media, 1),
        ));
    }
    assert!(service.cancel(&pending[0].0));
    assert!(matches!(
        service.start(1, &doc, Media, 1),
        Err(StartError::Busy)
    ));
    assert_eq!(
        finish(&mut service, &pending[0].0),
        Err(LiveError::Cancelled)
    );
    let dropped = service.start(1, &doc, Media, 2).unwrap();
    let abandoned = next(&calls, Media, 2);
    drop(dropped);
    for (request, _) in &pending {
        service.cancel(request);
    }
    wait_for_workers(&service);
    assert!(abandoned.send(Ok(Response::Delivered)).is_err());
    let last = service.start(1, &doc, Media, 3).unwrap();
    let last_reply = next(&calls, Media, 3);
    drop(service);
    assert!(last.0.permit.check().is_err());
    assert!(last_reply.send(Ok(Response::Delivered)).is_err());
}
