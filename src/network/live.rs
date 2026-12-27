//! Bounded, cancellable dispatch. Only the trusted controller owns job handles.

use super::{route, Dispatch, DispatchError, NetworkService, Response, Transport};
use crate::{Broker, Destination, Document};
use std::io;
use std::net::{Shutdown, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::thread::{self, JoinHandle};
use std::time::Duration;

#[cfg(test)]
#[path = "live_tests.rs"]
mod tests;

/// Includes cancelled workers until joined and completed results awaiting poll.
pub const MAX_IN_FLIGHT: usize = 8;

/// Attach the socket before connecting. Hold a fresh Permit::begin_io guard for
/// the nonblocking connect and for each nonblocking handshake or data write.
/// Bound all waits independently. Shutdown can fail and cannot recall packets
/// already submitted to the kernel.
pub trait LiveTransport: Transport + Clone + Send + 'static {
    fn exchange_live(
        &mut self,
        target: Destination,
        sequence: u32,
        permit: &Permit,
    ) -> Result<Response, Self::Error>;
}

/// One revocation flag per request, including its redirects. A transport may
/// register a single socket per hop. The mutex serializes socket registration
/// and individual nonblocking operations with revocation.
pub struct Permit {
    revoked: AtomicBool,
    socket: Mutex<Option<TcpStream>>,
    wake: Condvar,
}

impl Permit {
    fn new() -> Self {
        Self {
            revoked: AtomicBool::new(false),
            socket: Mutex::new(None),
            wake: Condvar::new(),
        }
    }

    /// A snapshot for early exits. Use begin_io for the final authorization.
    pub fn check(&self) -> io::Result<()> {
        if self.revoked.load(Ordering::Acquire) || self.socket.is_poisoned() {
            return Err(io::ErrorKind::ConnectionAborted.into());
        }
        Ok(())
    }

    fn active_socket(&self) -> io::Result<MutexGuard<'_, Option<TcpStream>>> {
        let slot = self
            .socket
            .lock()
            .map_err(|_| io::ErrorKind::ConnectionAborted)?;
        // A previous check may have raced with revocation while acquiring the lock.
        self.check()?;
        Ok(slot)
    }

    /// Bind the guard to a local for exactly one nonblocking socket operation.
    /// Release it before retries, waits, TLS processing or any other permit call.
    pub fn begin_io(&self) -> io::Result<impl Drop + '_> {
        self.active_socket()
    }

    /// Pause between nonblocking probes until timeout or revocation. A timeout
    /// implies neither readiness nor authority to send. Enforce a total deadline.
    pub fn wait_for_io(&self, duration: Duration) -> io::Result<()> {
        self.wait_while_active(self.active_socket()?, duration)
    }

    fn wait_while_active(
        &self,
        slot: MutexGuard<'_, Option<TcpStream>>,
        duration: Duration,
    ) -> io::Result<()> {
        let (_slot, _) = self
            .wake
            .wait_timeout_while(slot, duration, |_| self.check().is_ok())
            .map_err(|_| io::ErrorKind::ConnectionAborted)?;
        self.check()
    }

    pub fn attach(&self, stream: &TcpStream) -> io::Result<()> {
        self.check()?;
        let copy = stream.try_clone()?;
        let mut slot = self.active_socket()?;
        if slot.is_some() {
            return Err(io::ErrorKind::AlreadyExists.into());
        }
        *slot = Some(copy);
        Ok(())
    }

    fn detach(&self) -> Option<TcpStream> {
        self.socket.lock().unwrap_or_else(|e| e.into_inner()).take()
    }

    fn revoke(&self) -> bool {
        // Stop new admissions first. Taking the same lock drains any operation
        // admitted before the flag changed and prevents a missed wakeup.
        let first = !self.revoked.swap(true, Ordering::AcqRel);
        let socket = self.detach();
        self.wake.notify_all();
        if let Some(socket) = socket {
            let _ = socket.shutdown(Shutdown::Both);
        }
        first
    }
}

struct Scope {
    tab: u64,
    document: Document,
    revision: Option<u64>,
    permit: Permit,
}

/// Opaque owner identity. Dropping it abandons delivery and interrupts I/O.
#[must_use]
pub struct Request(Arc<Scope>);

impl Drop for Request {
    fn drop(&mut self) {
        self.0.permit.revoke();
    }
}

#[derive(Debug, Eq, PartialEq)]
pub enum StartError {
    Denied(Dispatch),
    Busy,
    Spawn,
}

#[derive(Debug, Eq, PartialEq)]
pub enum LiveError<E> {
    Cancelled,
    Unknown,
    Worker,
    Dispatch(DispatchError<E>),
}

type Outcome<E> = Result<(Destination, Dispatch), LiveError<E>>;

pub(super) struct Job<E> {
    scope: Arc<Scope>,
    worker: JoinHandle<Outcome<E>>,
}

fn perform<T: LiveTransport>(
    mut transport: T,
    broker: Arc<Broker>,
    scope: Arc<Scope>,
    destination: Destination,
    sequence: u32,
) -> Outcome<T::Error> {
    route(
        &broker,
        scope.tab,
        &scope.document,
        destination,
        LiveError::Dispatch(DispatchError::RedirectLimit),
        |target, decision| {
            if scope.revision != decision.revision || scope.permit.check().is_err() {
                return Err(LiveError::Cancelled);
            }
            let response = transport.exchange_live(target, sequence, &scope.permit);
            drop(scope.permit.detach());
            response.map_err(|e| LiveError::Dispatch(DispatchError::Transport(e)))
        },
    )
}

impl<T: Transport> NetworkService<T> {
    pub(super) fn job_documents(&self) -> impl Iterator<Item = (u64, &Document)> {
        self.jobs
            .iter()
            .map(|job| (job.scope.tab, &job.scope.document))
    }

    pub(super) fn revoke_tab(&self, tab: u64, document: Option<&Document>) {
        for job in &self.jobs {
            if job.scope.tab == tab
                && document.is_none_or(|doc| Arc::ptr_eq(&doc.0, &job.scope.document.0))
            {
                job.scope.permit.revoke();
            }
        }
    }

    pub(super) fn revoke_all(&self) {
        for job in &self.jobs {
            job.scope.permit.revoke();
        }
    }

    fn reap_abandoned(&mut self) {
        for index in (0..self.jobs.len()).rev() {
            let job = &self.jobs[index];
            // Only the controller, worker and non-cloneable Request own this Arc.
            if job.worker.is_finished() && Arc::strong_count(&job.scope) == 1 {
                let _ = self.jobs.swap_remove(index).worker.join();
            }
        }
    }

    /// Keep a cancelled worker in the budget until it has actually stopped.
    pub fn cancel(&mut self, request: &Request) -> bool {
        self.jobs
            .iter()
            .any(|job| Arc::ptr_eq(&job.scope, &request.0) && job.scope.permit.revoke())
    }

    /// Return None while running. Any other outcome consumes the result.
    /// The controller must publish in the same turn, before any state change.
    pub fn poll(&mut self, request: &Request) -> Result<Option<Dispatch>, LiveError<T::Error>> {
        let index = self
            .jobs
            .iter()
            .position(|job| Arc::ptr_eq(&job.scope, &request.0))
            .ok_or(LiveError::Unknown)?;
        if !self.jobs[index].worker.is_finished() {
            return Ok(None);
        }
        let Job { scope, worker } = self.jobs.swap_remove(index);
        let outcome = worker.join();
        // Shutdown often looks like a transport error. Revocation wins even
        // when the response had already arrived before this controller turn.
        if scope.permit.check().is_err() {
            return Err(LiveError::Cancelled);
        }
        let (target, result) = outcome.map_err(|_| LiveError::Worker)??;
        let current = self.broker.decide(scope.tab, &scope.document, target);
        if current.revision != scope.revision || current != result.decision {
            return Err(LiveError::Cancelled);
        }
        Ok(Some(result))
    }
}

impl<T: LiveTransport> NetworkService<T>
where
    T::Error: Send + 'static,
{
    /// Preflight before spawning. Workers repeat the check for every hop.
    pub fn start(
        &mut self,
        tab: u64,
        document: &Document,
        destination: Destination,
        sequence: u32,
    ) -> Result<Request, StartError> {
        let decision = self.broker.decide(tab, document, destination);
        if !decision.allows() {
            return Err(StartError::Denied(Dispatch {
                decision,
                attempts: 0,
            }));
        }
        self.reap_abandoned();
        if self.jobs.len() >= MAX_IN_FLIGHT {
            return Err(StartError::Busy);
        }
        let scope = Arc::new(Scope {
            tab,
            document: document.clone(),
            revision: decision.revision,
            permit: Permit::new(),
        });
        let owner = scope.clone();
        let broker = self.broker.clone();
        let transport = self.transport.clone();
        let worker = thread::Builder::new()
            .spawn(move || perform(transport, broker, owner, destination, sequence))
            .map_err(|_| StartError::Spawn)?;
        self.jobs.push(Job {
            scope: scope.clone(),
            worker,
        });
        Ok(Request(scope))
    }
}

impl<T: Transport> Drop for NetworkService<T> {
    fn drop(&mut self) {
        self.revoke_all();
        for job in self.jobs.drain(..) {
            let _ = job.worker.join();
        }
    }
}
