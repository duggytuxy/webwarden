//! Protection settings for trusted, synthetic top-level documents.
//! A tab caches its resolved settings under the same lock as the active rules.
//! Changing preferences never grants a document access to a different context.

use crate::{Broker, Document, Mode, Origin, State, Tab};
use std::collections::HashMap;
use std::sync::Arc;

/// The trusted driver marks disposable container IDs with this bit.
pub const TEMPORARY: u32 = 1 << 31;

const MAX_TABS: usize = 1024;
const MAX_CONFIGURED_CONTAINERS_PER_MODE: usize = 256;

/// The three active levels use the same network rules in this lab.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Level {
    Pause,
    Essential,
    #[default]
    Balanced,
    Enhanced,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Scope {
    Tab,
    Site,
    Container,
    Profile,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Settings {
    pub tab: Option<Level>,
    pub site: Option<Level>,
    pub container: Option<Level>,
    pub profile: Level,
    pub level: Level,
    pub source: Scope,
}

impl Settings {
    /// The site choice shown even when a tab override takes precedence.
    pub fn site_choice(&self) -> Level {
        self.site.unwrap_or_else(|| self.container_choice())
    }

    /// The container choice shown independently of site and tab overrides.
    pub fn container_choice(&self) -> Level {
        self.container.unwrap_or(self.profile)
    }

    fn resolve(
        tab: Option<Level>,
        site: Option<Level>,
        container: Option<Level>,
        profile: Level,
    ) -> Self {
        let (level, source) = if let Some(level) = tab {
            (level, Scope::Tab)
        } else if let Some(level) = site {
            (level, Scope::Site)
        } else if let Some(level) = container {
            (level, Scope::Container)
        } else {
            (profile, Scope::Profile)
        };
        Self {
            tab,
            site,
            container,
            profile,
            level,
            source,
        }
    }
}

#[derive(Clone, Copy, Eq, PartialEq)]
pub(super) struct Context {
    pub(super) origin: Origin,
    mode: Mode,
    container: u32,
}

#[derive(Default)]
struct Container {
    level: Option<Level>,
    // At most one entry per exact fixture origin.
    sites: HashMap<Origin, Level>,
}

#[derive(Default)]
pub(super) struct Profile {
    level: Level,
    containers: HashMap<u32, Container>,
}

impl Profile {
    fn settings(&self, context: Context, tab: Option<Level>) -> Settings {
        let container = self.containers.get(&context.container);
        let site = container.and_then(|c| c.sites.get(&context.origin).copied());
        Settings::resolve(tab, site, container.and_then(|c| c.level), self.level)
    }

    fn remember(&mut self, change: &Change) {
        let Context {
            origin, container, ..
        } = change.context;
        match change.scope {
            Scope::Tab => return,
            Scope::Profile => {
                self.level = change.value.unwrap_or_default();
                return;
            }
            Scope::Container | Scope::Site => {}
        }
        if change.value.is_none() && !self.containers.contains_key(&container) {
            return;
        }
        let settings = self.containers.entry(container).or_default();
        if change.scope == Scope::Container {
            settings.level = change.value;
        } else if let Some(level) = change.value {
            settings.sites.insert(origin, level);
        } else {
            settings.sites.remove(&origin);
        }
        if settings.level.is_none() && settings.sites.is_empty() {
            self.containers.remove(&container);
        }
    }
}

struct Change {
    tab: u64,
    context: Context,
    scope: Scope,
    value: Option<Level>,
}

impl Change {
    // Preview and publication must account for hidden overrides identically.
    fn apply(&self, tab: u64, current: &Tab) -> Settings {
        let here = current.context;
        let mut settings = current.settings;
        if here.mode != self.context.mode {
            return settings;
        }
        match self.scope {
            Scope::Tab if self.tab == tab => settings.tab = self.value,
            Scope::Site if self.context == here => settings.site = self.value,
            Scope::Container if self.context.container == here.container => {
                settings.container = self.value
            }
            Scope::Profile => settings.profile = self.value.unwrap_or_default(),
            _ => return settings,
        }
        Settings::resolve(
            settings.tab,
            settings.site,
            settings.container,
            settings.profile,
        )
    }
}

impl State {
    fn change(
        &self,
        tab: u64,
        document: &Document,
        scope: Scope,
        value: Option<Level>,
    ) -> Option<Change> {
        let context = self.current(tab, document)?.context;
        match scope {
            Scope::Tab | Scope::Site
                if matches!(context.origin, Origin::Home | Origin::Warning(_)) =>
            {
                return None;
            }
            Scope::Container | Scope::Profile if value == Some(Level::Pause) => return None,
            _ => {}
        }
        let containers = &self.profiles.get(&context.mode)?.containers;
        if matches!(scope, Scope::Site | Scope::Container)
            && value.is_some()
            && containers.len() >= MAX_CONFIGURED_CONTAINERS_PER_MODE
            && !containers.contains_key(&context.container)
        {
            return None;
        }
        Some(Change {
            tab,
            context,
            scope,
            value,
        })
    }

    // Check after replacing or removing the tab. Navigating inside the same
    // private session or disposable container must keep its shared settings.
    fn retire(&mut self, context: Context) {
        if context.mode == Mode::Private
            && !self.tabs.values().any(|t| t.context.mode == Mode::Private)
        {
            self.profiles.remove(&Mode::Private);
        } else if context.container & TEMPORARY != 0
            && !self
                .tabs
                .values()
                .any(|t| t.context.mode == context.mode && t.context.container == context.container)
        {
            if let Some(profile) = self.profiles.get_mut(&context.mode) {
                profile.containers.remove(&context.container);
            }
        }
    }
}

impl Broker {
    /// Retire the old handle on every commit. Preserve the tab override only
    /// inside the same live tab, origin, mode and container. At 1024 live tabs
    /// a new tab receives an inactive handle and cannot authorize requests.
    pub fn commit(&self, tab: u64, origin: Origin, mode: Mode, container: u32) -> Document {
        let document = Document(Arc::new(()));
        let Ok(mut state) = self.state.write() else {
            return document;
        };
        let context = Context {
            origin,
            mode,
            container,
        };
        let old = state.tabs.get(&tab);
        if old.is_none() && state.tabs.len() >= MAX_TABS {
            return document;
        }
        let level = old
            .filter(|old| old.context == context)
            .and_then(|old| old.settings.tab);
        let settings = state
            .profiles
            .entry(mode)
            .or_default()
            .settings(context, level);
        let current = Tab {
            document: document.clone(),
            context,
            settings,
        };
        if let Some(old) = state.tabs.insert(tab, current) {
            state.retire(old.context);
        }
        document
    }

    /// The driver must close a live tab before reusing its number.
    pub fn close(&self, tab: u64, document: &Document) -> bool {
        let Ok(mut state) = self.state.write() else {
            return false;
        };
        let Some(current) = state.current(tab, document) else {
            return false;
        };
        let context = current.context;
        state.tabs.remove(&tab);
        state.retire(context);
        true
    }

    /// Return a snapshot for display. Only decide can authorize a request.
    pub fn settings(&self, tab: u64, document: &Document) -> Option<Settings> {
        Some(self.state.read().ok()?.current(tab, document)?.settings)
    }

    /// Clear with None. Profiles reset to Balanced. Only tabs and sites can
    /// pause. Each mode can retain settings for 256 distinct containers.
    pub fn configure(
        &self,
        tab: u64,
        document: &Document,
        scope: Scope,
        value: Option<Level>,
    ) -> bool {
        let Ok(mut state) = self.state.write() else {
            return false;
        };
        let Some(change) = state.change(tab, document, scope, value) else {
            return false;
        };
        if scope == Scope::Tab {
            let Some(current) = state.tabs.get_mut(&tab) else {
                return false;
            };
            current.settings = change.apply(tab, current);
        } else {
            let Some(profile) = state.profiles.get_mut(&change.context.mode) else {
                return false;
            };
            profile.remember(&change);
            for (&id, current) in &mut state.tabs {
                current.settings = change.apply(id, current);
            }
        }
        true
    }

    /// Resetting a tab pause restores inheritance, including any site pause.
    pub fn pause(&self, tab: u64, document: &Document, paused: bool) -> bool {
        self.configure(tab, document, Scope::Tab, paused.then_some(Level::Pause))
    }

    /// The network controller owns all writes to its broker. Preview only
    /// its bounded job list and release the lock before any socket operation.
    pub(crate) fn affected_tabs<'a>(
        &self,
        tab: u64,
        document: &Document,
        scope: Scope,
        value: Option<Level>,
        jobs: impl Iterator<Item = (u64, &'a Document)>,
    ) -> Option<Vec<u64>> {
        let state = self.state.read().ok()?;
        let change = state.change(tab, document, scope, value)?;
        let mut affected = Vec::new();
        for (id, handle) in jobs {
            if let Some(current) = state.current(id, handle) {
                if change.apply(id, current).level != current.settings.level
                    && !affected.contains(&id)
                {
                    affected.push(id);
                }
            }
        }
        Some(affected)
    }
}
