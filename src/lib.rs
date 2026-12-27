#![forbid(unsafe_code)]

//! Closed, in-memory policy experiment. Trusted drivers assign tabs, origins
//! and permissions. The network service owns its broker and dispatches each
//! approved hop. Each mode represents one synthetic profile.

pub mod controls;
pub mod network;
pub mod raster;
#[cfg(unix)]
pub mod render;
mod settings;
pub mod snapshot;
pub use settings::{Level, Scope, Settings, TEMPORARY};

use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, RwLock};

/// Fixed synthetic classifications. A warning permits no network traffic.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Risk {
    Suspicious,
    Malicious,
    Disclosure,
}

/// One exact fixture origin or a local browser-owned document.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Origin {
    Journal,
    Studio,
    Mail,
    Agenda,
    Notes,
    Home,
    /// Only the local warning commits. The rejected page gets no document.
    Warning(Risk),
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Mode {
    Regular,
    Private,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Destination {
    Media,
    Tracker,
    Beacon,
    Manual,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Verdict {
    Allow,
    Paused,
    BlockTracker,
    BlockManual,
    BlockRisk(Risk),
    Hold,
    InvalidContext,
}

#[must_use]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Decision {
    pub revision: Option<u64>,
    pub verdict: Verdict,
}

impl Decision {
    pub fn allows(&self) -> bool {
        matches!(self.verdict, Verdict::Allow | Verdict::Paused)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum UpdateError {
    InvalidRules,
    StaleRevision,
}

#[derive(Clone, Copy)]
struct Snapshot {
    revision: u64,
    block_beacon: bool,
}

impl Snapshot {
    fn check_fresh(&self, current: Option<Self>) -> Result<(), UpdateError> {
        if self.revision == 0 || current.is_some_and(|policy| self.revision <= policy.revision) {
            return Err(UpdateError::StaleRevision);
        }
        Ok(())
    }
}

/// An opaque, process-local identity. A retained handle keeps only its
/// allocation alive, never a site, a profile or the permission to pause.
#[derive(Clone)]
pub struct Document(Arc<()>);

struct Tab {
    document: Document,
    context: settings::Context,
    settings: Settings,
}

impl Tab {
    fn owns(&self, document: &Document) -> bool {
        Arc::ptr_eq(&self.document.0, &document.0)
    }
}

#[derive(Default)]
struct State {
    // A bounded ordered map avoids hashing integer tab IDs on every hop.
    tabs: BTreeMap<u64, Tab>,
    profiles: HashMap<Mode, settings::Profile>,
    policy: Option<Snapshot>,
}

impl State {
    fn current(&self, tab: u64, document: &Document) -> Option<&Tab> {
        self.tabs.get(&tab).filter(|current| current.owns(document))
    }
}

#[derive(Default)]
pub struct Broker {
    state: RwLock<State>,
}

impl Broker {
    /// The driver supplies one complete fixture. A truncated stream ending
    /// after the first rule would be indistinguishable from the shorter list.
    pub fn install(&self, revision: u64, rules: &[u8]) -> Result<(), UpdateError> {
        self.publish(self.prepare(revision, rules)?)
    }

    fn prepare(&self, revision: u64, rules: &[u8]) -> Result<Snapshot, UpdateError> {
        let candidate = Snapshot {
            revision,
            block_beacon: match rules {
                b"tracker\n" => false,
                b"tracker\nbeacon\n" => true,
                _ => return Err(UpdateError::InvalidRules),
            },
        };
        let state = self.state.read().map_err(|_| UpdateError::InvalidRules)?;
        candidate.check_fresh(state.policy)?;
        Ok(candidate)
    }

    fn publish(&self, candidate: Snapshot) -> Result<(), UpdateError> {
        let mut state = self.state.write().map_err(|_| UpdateError::InvalidRules)?;
        // A standalone Broker may have competing publishers.
        candidate.check_fresh(state.policy)?;
        state.policy = Some(candidate);
        Ok(())
    }

    /// Decide one hop only. Copy the complete policy and pause together
    /// while checking the live document. A redirect needs a new decision.
    pub fn decide(&self, tab: u64, document: &Document, destination: Destination) -> Decision {
        let (policy, paused) = {
            let Ok(state) = self.state.read() else {
                return Decision {
                    revision: None,
                    verdict: Verdict::Hold,
                };
            };
            let Some(current) = state.current(tab, document) else {
                return Decision {
                    revision: None,
                    verdict: Verdict::InvalidContext,
                };
            };
            let Some(policy) = state.policy else {
                return Decision {
                    revision: None,
                    verdict: Verdict::Hold,
                };
            };
            // Check every destination before consulting optional protections.
            if let Origin::Warning(risk) = current.context.origin {
                return Decision {
                    revision: Some(policy.revision),
                    verdict: Verdict::BlockRisk(risk),
                };
            }
            (policy, current.settings.level == Level::Pause)
        };
        let verdict = match destination {
            Destination::Manual => Verdict::BlockManual,
            Destination::Media => Verdict::Allow,
            Destination::Beacon if !policy.block_beacon => Verdict::Allow,
            Destination::Tracker | Destination::Beacon if paused => Verdict::Paused,
            Destination::Tracker | Destination::Beacon => Verdict::BlockTracker,
        };
        Decision {
            revision: Some(policy.revision),
            verdict,
        }
    }
}
