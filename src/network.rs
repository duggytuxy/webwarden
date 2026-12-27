//! Request dispatch for the closed WardenCore workload.
//!
//! The trusted owner submits document handles and typed destinations. No caller
//! can submit a cached decision as authorization or borrow this service's broker.
//! The synchronous driver holds an exclusive borrow through each dispatch.
//! Live workers use revocable permits and return results to the controller.
//! Only the controller can publish a result. No broker lock spans an exchange.

use crate::{
    Broker, Decision, Destination, Document, Level, Mode, Origin, Scope, Settings, UpdateError,
};
use std::sync::Arc;

mod live;
pub use live::{LiveError, LiveTransport, Permit, Request, StartError, MAX_IN_FLIGHT};

/// At most one initial exchange and three approved follow-ups per dispatch.
pub const MAX_REDIRECTS: u8 = 3;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Response {
    Delivered,
    Redirect(Destination),
}

/// Trusted single-hop I/O. Construction must not connect or resolve a host.
/// Map each destination to its fixed endpoint, enforce a deadline, and reject
/// unknown targets. Never retry or follow a redirect inside this method.
/// A transport that ignores this contract is outside the lab's trust model.
pub trait Transport {
    type Error;

    fn exchange(
        &mut self,
        destination: Destination,
        sequence: u32,
    ) -> Result<Response, Self::Error>;
}

/// Terminal decision and number of actual exchanges, including prior redirects.
/// A rejected redirect counts its source exchange but never its denied target.
#[must_use]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Dispatch {
    pub decision: Decision,
    pub attempts: u8,
}

#[derive(Debug, Eq, PartialEq)]
pub enum DispatchError<E> {
    Transport(E),
    RedirectLimit,
}

pub struct NetworkService<T: Transport> {
    broker: Arc<Broker>,
    transport: T,
    jobs: Vec<live::Job<T::Error>>,
}

impl<T: Transport> NetworkService<T> {
    pub fn new(transport: T) -> Self {
        Self {
            broker: Arc::new(Broker::default()),
            transport,
            jobs: Vec::new(),
        }
    }

    /// Retire the old document on every commit. Close the tab before ID reuse.
    pub fn commit(&mut self, tab: u64, origin: Origin, mode: Mode, container: u32) -> Document {
        self.revoke_tab(tab, None);
        self.broker.commit(tab, origin, mode, container)
    }

    pub fn close(&mut self, tab: u64, document: &Document) -> bool {
        self.revoke_tab(tab, Some(document));
        self.broker.close(tab, document)
    }

    /// Read the current overrides and effective level for a live document.
    pub fn settings(&self, tab: u64, document: &Document) -> Option<Settings> {
        self.broker.settings(tab, document)
    }

    /// Set an override or clear it to inherit. A change of source alone keeps
    /// work valid. A change of level invalidates even results awaiting poll.
    pub fn configure(
        &mut self,
        tab: u64,
        document: &Document,
        scope: Scope,
        value: Option<Level>,
    ) -> bool {
        // Only this controller writes its broker. Preview the bounded job set
        // and release the policy lock before draining any socket operations.
        let Some(affected) =
            self.broker
                .affected_tabs(tab, document, scope, value, self.job_documents())
        else {
            return false;
        };
        for id in affected {
            self.revoke_tab(id, None);
        }
        self.broker.configure(tab, document, scope, value)
    }

    /// Set a tab pause or return the tab to its inherited level.
    pub fn pause(&mut self, tab: u64, document: &Document, paused: bool) -> bool {
        self.configure(tab, document, Scope::Tab, paused.then_some(Level::Pause))
    }

    pub fn install(&mut self, revision: u64, rules: &[u8]) -> Result<(), UpdateError> {
        // Only this controller writes its broker. Keep the prior policy active
        // while interrupting obsolete work and retain no lock across shutdown.
        let candidate = self.broker.prepare(revision, rules)?;
        self.revoke_all();
        self.broker.publish(candidate)
    }

    /// Evaluate each hop immediately before I/O. The sequence correlates
    /// observations across hops and carries no authority.
    pub fn dispatch(
        &mut self,
        tab: u64,
        document: &Document,
        destination: Destination,
        sequence: u32,
    ) -> Result<Dispatch, DispatchError<T::Error>> {
        route(
            &self.broker,
            tab,
            document,
            destination,
            DispatchError::RedirectLimit,
            |target, _| {
                self.transport
                    .exchange(target, sequence)
                    .map_err(DispatchError::Transport)
            },
        )
        .map(|(_, result)| result)
    }
}

/// Both drivers follow the same bounded path. A redirect carries no authority.
fn route<E>(
    broker: &Broker,
    tab: u64,
    document: &Document,
    mut target: Destination,
    limit: E,
    mut exchange: impl FnMut(Destination, Decision) -> Result<Response, E>,
) -> Result<(Destination, Dispatch), E> {
    for attempts in 0..=MAX_REDIRECTS {
        let decision = broker.decide(tab, document, target);
        if !decision.allows() {
            return Ok((target, Dispatch { decision, attempts }));
        }
        match exchange(target, decision)? {
            Response::Delivered => {
                return Ok((
                    target,
                    Dispatch {
                        decision,
                        attempts: attempts + 1,
                    },
                ));
            }
            Response::Redirect(next) => target = next,
        }
    }
    Err(limit)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Destination::*, Verdict};
    use std::collections::VecDeque;

    #[derive(Default)]
    struct Recorder {
        calls: Vec<(Destination, u32)>,
        replies: VecDeque<Result<Response, &'static str>>,
    }

    impl Transport for Recorder {
        type Error = &'static str;

        fn exchange(
            &mut self,
            target: Destination,
            sequence: u32,
        ) -> Result<Response, Self::Error> {
            self.calls.push((target, sequence));
            self.replies.pop_front().unwrap_or(Ok(Response::Delivered))
        }
    }

    fn setup() -> (NetworkService<Recorder>, Document) {
        let mut service = NetworkService::new(Recorder::default());
        let doc = service.commit(1, Origin::Journal, Mode::Regular, 0);
        (service, doc)
    }

    #[test]
    fn held_foreign_and_retired_documents_have_no_io() {
        let (mut service, doc) = setup();
        assert!(service.pause(1, &doc, true));
        assert_eq!(service.install(1, b""), Err(UpdateError::InvalidRules));
        for destination in [Media, Tracker, Beacon, Manual] {
            let result = service.dispatch(1, &doc, destination, 9).unwrap();
            assert_eq!(result.decision.verdict, Verdict::Hold);
            assert_eq!(result.attempts, 0);
        }
        service.install(1, b"tracker\n").unwrap();
        let other = service.commit(2, Origin::Journal, Mode::Regular, 0);
        let fresh = service.commit(1, Origin::Journal, Mode::Regular, 0);
        for stale in [doc, other, setup().1] {
            assert!(!service.pause(1, &stale, true));
            assert!(!service.close(1, &stale));
            let result = service.dispatch(1, &stale, Media, 9).unwrap();
            assert_eq!(result.decision.verdict, Verdict::InvalidContext);
            assert_eq!(result.attempts, 0);
        }
        assert!(service.close(1, &fresh));
        let result = service.dispatch(1, &fresh, Media, 9).unwrap();
        assert_eq!(result.decision.verdict, Verdict::InvalidContext);
        assert!(service.transport.calls.is_empty());
    }

    #[test]
    fn changing_rules_or_document_scope_prevents_reuse_of_prior_permissions() {
        let (mut service, doc) = setup();
        service.install(1, b"tracker\n").unwrap();
        let first = service.dispatch(1, &doc, Beacon, 1).unwrap();
        assert_eq!(first.decision.verdict, Verdict::Allow);
        service.install(2, b"tracker\nbeacon\n").unwrap();
        assert_eq!(service.install(3, b"bad"), Err(UpdateError::InvalidRules));
        assert_eq!(
            service.install(1, b"tracker\n"),
            Err(UpdateError::StaleRevision)
        );
        let denied = service.dispatch(1, &doc, Beacon, 1).unwrap();
        assert_eq!(denied.decision.revision, Some(2));
        assert_eq!(denied.decision.verdict, Verdict::BlockTracker);
        assert!(service.pause(1, &doc, true));
        let paused = service.dispatch(1, &doc, Beacon, 2).unwrap();
        assert_eq!(paused.decision.verdict, Verdict::Paused);
        let sibling = service.commit(2, Origin::Journal, Mode::Regular, 0);
        let private = service.commit(1, Origin::Journal, Mode::Private, 0);
        for (tab, current) in [(1, private), (2, sibling)] {
            let result = service.dispatch(tab, &current, Beacon, 2).unwrap();
            assert_eq!(result.decision.verdict, Verdict::BlockTracker);
        }
        assert_eq!(service.transport.calls, [(Beacon, 1), (Beacon, 2)]);
    }

    #[test]
    fn redirects_cannot_inherit_the_source_permission() {
        let (mut service, doc) = setup();
        service.install(1, b"tracker\n").unwrap();
        for (paused, target, verdict) in [
            (false, Tracker, Verdict::BlockTracker),
            (true, Manual, Verdict::BlockManual),
        ] {
            assert!(service.pause(1, &doc, paused));
            service
                .transport
                .replies
                .push_back(Ok(Response::Redirect(target)));
            let result = service.dispatch(1, &doc, Media, 4).unwrap();
            assert_eq!(result.decision.verdict, verdict);
            assert_eq!(result.attempts, 1);
        }
        assert_eq!(service.transport.calls, [(Media, 4), (Media, 4)]);
    }

    #[test]
    fn redirect_limit_bounds_exchanges_even_for_allowed_targets() {
        let (mut service, doc) = setup();
        service.install(1, b"tracker\n").unwrap();
        let redirect = Ok(Response::Redirect(Beacon));
        service.transport.replies = VecDeque::from([redirect; 3]);
        let result = service.dispatch(1, &doc, Media, 7).unwrap();
        assert_eq!(result.attempts, 4);
        assert_eq!(
            service.transport.calls,
            [(Media, 7), (Beacon, 7), (Beacon, 7), (Beacon, 7)]
        );
        service.transport.calls.clear();
        service.transport.replies = VecDeque::from([redirect; 4]);
        assert_eq!(
            service.dispatch(1, &doc, Beacon, 8),
            Err(DispatchError::RedirectLimit)
        );
        assert_eq!(service.transport.calls, [(Beacon, 8); 4]);
    }

    #[test]
    fn transport_failure_never_retries_or_changes_the_policy() {
        let (mut service, doc) = setup();
        service.install(1, b"tracker\n").unwrap();
        service.transport.replies.push_back(Err("TLS"));
        assert_eq!(
            service.dispatch(1, &doc, Media, 3),
            Err(DispatchError::Transport("TLS"))
        );
        let denied = service.dispatch(1, &doc, Tracker, 4).unwrap();
        assert_eq!(denied.decision.verdict, Verdict::BlockTracker);
        assert_eq!(service.transport.calls, [(Media, 3)]);
    }
}
