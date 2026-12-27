//! Trusted local browser controls. Only the owner of the panel can address a
//! tab. Site, container and document identity for an edit come from that tab.
//! The rendering processes have no access to this channel.

use crate::network::{NetworkService, Transport};
use crate::raster;
use crate::{
    Destination, Document, Level, Mode, Origin, Risk, Scope, Settings, Verdict, TEMPORARY,
};
use std::io::{self, ErrorKind};

pub const MAX_COMMAND: usize = 64;
const SITES: [Origin; 9] = [
    Origin::Home,
    Origin::Journal,
    Origin::Mail,
    Origin::Agenda,
    Origin::Studio,
    Origin::Notes,
    // These selections commit local warnings, never the proposed pages.
    Origin::Warning(Risk::Suspicious), // 5, review.example
    Origin::Warning(Risk::Malicious),  // 6, malware.example
    Origin::Warning(Risk::Disclosure), // 7, transfer.example
];

fn site(text: &str) -> Option<Origin> {
    let n: i8 = text.parse().ok()?;
    if n.to_string() != text {
        return None;
    }
    SITES.get(usize::try_from(n.checked_add(1)?).ok()?).copied()
}

fn number(text: &str) -> Option<u32> {
    let n: u32 = text.parse().ok()?;
    (n.to_string() == text).then_some(n)
}

struct Tab {
    id: u32,
    origin: Origin,
    context: u32,
    container: u32,
    document: Document,
}

/// An immutable response for one selected document. Counts cover one
/// warning decision, four normal fixture decisions or none for Home.
#[derive(Debug)]
pub struct View {
    pub seq: u32,
    pub id: u32,
    pub site: i8,
    pub context: u32,
    pub settings: Settings,
    pub risk: Option<Risk>,
    pub blocked: u8,
    pub cosmetic: u8,
    /// Absent on Home and local warnings. Never reuse the previous frame.
    pub tile: Option<[u8; 64]>,
}

/// The UI is one regular session. No input can switch a profile, supply a
/// destination, set a counter or provide an already-authorized decision.
pub struct Panel<T: Transport> {
    service: NetworkService<T>,
    seq: u32,
    serial: u32,
    tabs: Vec<Tab>,
    active: usize,
    failed: bool,
}

impl<T: Transport> Panel<T> {
    pub fn new(transport: T) -> io::Result<Self> {
        let mut service = NetworkService::new(transport);
        service
            .install(1, b"tracker\nbeacon\n")
            .map_err(|_| ErrorKind::InvalidData)?;
        let mut panel = Self {
            service,
            seq: 0,
            serial: 0,
            tabs: Vec::new(),
            active: 0,
            failed: false,
        };
        for (origin, context) in [
            (Origin::Home, 0),
            (Origin::Journal, 1),
            (Origin::Mail, 2),
            (Origin::Agenda, 2),
        ] {
            panel.open(origin, context).ok_or(ErrorKind::InvalidData)?;
        }
        panel.active = 0;
        Ok(panel)
    }

    fn open(&mut self, origin: Origin, context: u32) -> Option<()> {
        if self.tabs.len() >= 12 || context > 3 || self.serial >= TEMPORARY - 1 {
            return None;
        }
        self.serial += 1;
        let id = self.serial;
        let container = if context == 3 {
            TEMPORARY | id
        } else {
            context
        };
        let document = self
            .service
            .commit(id.into(), origin, Mode::Regular, container);
        self.active = self.tabs.len();
        self.tabs.push(Tab {
            id,
            origin,
            context,
            container,
            document,
        });
        Some(())
    }

    fn index(&self, id: &str) -> Option<usize> {
        let id = number(id)?;
        self.tabs.iter().position(|tab| tab.id == id)
    }

    fn close(&mut self, index: usize, fallback: u32) -> Option<()> {
        if !matches!(fallback, 0 | 3) {
            return None;
        }
        let tab = self.tabs.remove(index);
        self.service
            .close(tab.id.into(), &tab.document)
            .then_some(())?;
        if self.tabs.is_empty() {
            return self.open(Origin::Home, fallback);
        }
        if self.active > index || self.active == self.tabs.len() {
            self.active -= 1;
        }
        Some(())
    }

    fn set(&mut self, scope: &str, value: &str) -> Option<()> {
        let tab = &self.tabs[self.active];
        let scope = match scope {
            "tab" => Scope::Tab,
            "site" => Scope::Site,
            "container" => Scope::Container,
            "profile" => Scope::Profile,
            _ => return None,
        };
        let level = match value {
            "reset" => None,
            "pause" => Some(Level::Pause),
            "essential" => Some(Level::Essential),
            "balanced" => Some(Level::Balanced),
            "enhanced" => Some(Level::Enhanced),
            _ => return None,
        };
        self.service
            .configure(tab.id.into(), &tab.document, scope, level)
            .then_some(())
    }

    fn apply(&mut self, line: &str) -> Option<()> {
        if line.len() > MAX_COMMAND || !line.is_ascii() {
            return None;
        }
        let words: Vec<_> = line.split(' ').collect();
        let (seq, cmd) = words.split_first()?;
        if number(seq)? != self.seq {
            return None;
        }
        match cmd {
            ["init"] if self.seq == 0 => Some(()),
            _ if self.seq == 0 => None,
            ["select", id] => {
                self.active = self.index(id)?;
                Some(())
            }
            ["open", origin, context] => self.open(site(origin)?, number(context)?),
            ["close", id, fallback] => self.close(self.index(id)?, number(fallback)?),
            ["navigate", origin] => {
                let tab = &mut self.tabs[self.active];
                tab.origin = site(origin)?;
                tab.document =
                    self.service
                        .commit(tab.id.into(), tab.origin, Mode::Regular, tab.container);
                Some(())
            }
            ["set", scope, value] => self.set(scope, value),
            _ => None,
        }
    }

    fn snapshot(&mut self) -> Option<View> {
        let tab = &self.tabs[self.active];
        let settings = self.service.settings(tab.id.into(), &tab.document)?;
        let site = SITES.iter().position(|&s| s == tab.origin)? as i8 - 1;
        let mut tile = None;
        let mut blocked = 0;
        let mut cosmetic = 0;
        let mut risk = None;
        if let Origin::Warning(expected) = tab.origin {
            // Use an independently denied slot. Even a missing warning rule
            // must fail the session without sending an exchange.
            let event = self
                .service
                .dispatch(tab.id.into(), &tab.document, Destination::Manual, self.seq)
                .ok()?;
            if event.attempts != 0
                || event.decision.revision != Some(1)
                || event.decision.verdict != Verdict::BlockRisk(expected)
            {
                return None;
            }
            risk = Some(expected);
            blocked = 1;
        } else if tab.origin != Origin::Home {
            // The desktop fixtures allow exactly one hop. A redirect, a stale
            // revision or any disagreement with the live scope retires the view.
            let mut dispatch = |target| {
                self.service
                    .dispatch(tab.id.into(), &tab.document, target, self.seq)
                    .ok()
            };
            let media = dispatch(Destination::Media)?;
            if media.attempts != 1
                || media.decision.verdict != Verdict::Allow
                || media.decision.revision != Some(1)
            {
                return None;
            }
            let tracker = dispatch(Destination::Tracker)?;
            let beacon = dispatch(Destination::Beacon)?;
            let manual = dispatch(Destination::Manual)?;
            let mask = raster::grants([media, tracker, manual]).ok()?;
            if beacon != tracker || (mask == 3) != (settings.level == Level::Pause) {
                return None;
            }
            let label = *raster::MEDIA.get(usize::try_from(site).ok()?)?;
            let frame = raster::paint(label, mask).ok()?;
            raster::verify_tile(&frame, label, mask).ok()?;
            tile = Some(frame);
            blocked = 1 + u8::from(tracker.attempts == 0) + u8::from(beacon.attempts == 0);
            cosmetic = match settings.level {
                Level::Pause | Level::Essential => 0,
                Level::Balanced => 1,
                Level::Enhanced => 2,
            };
        }
        Some(View {
            seq: self.seq,
            id: tab.id,
            site,
            context: tab.context,
            settings,
            risk,
            blocked,
            cosmetic,
            tile,
        })
    }

    /// Retire the entire session on a malformed command, replay, lost response
    /// or failed exchange. No stateful retries or guessed acknowledgements.
    pub fn command(&mut self, line: &str) -> io::Result<View> {
        if self.failed {
            return Err(ErrorKind::BrokenPipe.into());
        }
        self.failed = true;
        self.apply(line).ok_or(ErrorKind::InvalidInput)?;
        self.seq = self.seq.checked_add(1).ok_or(ErrorKind::InvalidData)?;
        let view = self.snapshot().ok_or(ErrorKind::InvalidData)?;
        self.failed = false;
        Ok(view)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::network::Response;

    struct Recorder;

    impl Transport for Recorder {
        type Error = ();
        fn exchange(&mut self, target: Destination, _: u32) -> Result<Response, ()> {
            assert_ne!(target, Destination::Manual);
            Ok(Response::Delivered)
        }
    }

    #[test]
    fn committed_tile_follows_the_selected_site_and_expires_on_warning() {
        let mut panel = Panel::new(Recorder).unwrap();
        assert_eq!(panel.command("0 init").unwrap().tile, None);
        for (site, &label) in raster::MEDIA.iter().enumerate() {
            let seq = site * 2 + 1;
            let selected = panel.command(&format!("{seq} navigate {site}")).unwrap();
            let frame = selected.tile.unwrap();
            assert_eq!((frame[0], selected.blocked), (label, 3));
            assert!(!frame.contains(&b'T'));
            let paused = panel
                .command(&format!("{} set tab pause", seq + 1))
                .unwrap();
            let frame = paused.tile.unwrap();
            assert_eq!((frame[0], paused.blocked), (label, 1));
            assert_eq!(frame.iter().filter(|&&b| b == b'T').count(), 12);
            assert!(!frame.contains(&b'X'));
        }
        for (seq, site) in [(11, 5), (12, 6), (13, 7), (14, -1)] {
            assert_eq!(
                panel
                    .command(&format!("{seq} navigate {site}"))
                    .unwrap()
                    .tile,
                None
            );
        }
    }

    #[test]
    fn a_redirected_media_result_never_commits_a_tile() {
        struct Redirect;
        impl Transport for Redirect {
            type Error = ();
            fn exchange(&mut self, _: Destination, _: u32) -> Result<Response, ()> {
                Ok(Response::Redirect(Destination::Manual))
            }
        }
        let mut panel = Panel::new(Redirect).unwrap();
        assert_eq!(panel.command("0 init").unwrap().tile, None);
        assert_eq!(
            panel.command("1 select 2").unwrap_err().kind(),
            ErrorKind::InvalidData
        );
        assert_eq!(
            panel.command("1 select 1").unwrap_err().kind(),
            ErrorKind::BrokenPipe
        );
    }
}
