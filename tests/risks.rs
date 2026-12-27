#![forbid(unsafe_code)]

use std::io::ErrorKind;
use std::sync::{Arc, Mutex};
use wardencore::controls::{Panel, MAX_COMMAND};
use wardencore::network::{LiveTransport, NetworkService, Permit, Response, StartError, Transport};
use wardencore::{Destination, Level, Mode, Origin, Risk, Scope, Verdict, TEMPORARY};

const WARNINGS: [(i8, Risk); 3] = [
    (5, Risk::Suspicious),
    (6, Risk::Malicious),
    (7, Risk::Disclosure),
];

#[derive(Default, Clone)]
struct Recorder(Arc<Mutex<Vec<(Destination, u32)>>>);

impl Transport for Recorder {
    type Error = ();

    fn exchange(&mut self, target: Destination, seq: u32) -> Result<Response, ()> {
        self.0.lock().unwrap().push((target, seq));
        Ok(Response::Delivered)
    }
}

impl LiveTransport for Recorder {
    fn exchange_live(&mut self, target: Destination, seq: u32, _: &Permit) -> Result<Response, ()> {
        self.exchange(target, seq)
    }
}

#[test]
fn mandatory_denial_precedes_every_destination_and_survives_policy_changes() {
    for mode in [Mode::Regular, Mode::Private] {
        for (_, risk) in WARNINGS {
            let recorder = Recorder::default();
            let mut service = NetworkService::new(recorder.clone());
            let prior = service.commit(1, Origin::Journal, mode, TEMPORARY);
            assert!(service.configure(1, &prior, Scope::Site, Some(Level::Pause)));
            assert!(service.pause(1, &prior, true));
            let warning = service.commit(1, Origin::Warning(risk), mode, TEMPORARY);
            assert!(service.settings(1, &prior).is_none());
            assert!(!service.pause(1, &prior, true));
            assert!(!service.pause(1, &warning, true));
            let held = service
                .dispatch(1, &warning, Destination::Media, 1)
                .unwrap();
            assert_eq!((held.attempts, held.decision.verdict), (0, Verdict::Hold));
            for (revision, level) in [
                (1, Level::Essential),
                (2, Level::Balanced),
                (3, Level::Enhanced),
            ] {
                service.install(revision, b"tracker\n").unwrap();
                assert!(service.configure(1, &warning, Scope::Container, Some(level)));
                assert_eq!(service.settings(1, &warning).unwrap().level, level);
                for destination in [
                    Destination::Media,
                    Destination::Tracker,
                    Destination::Beacon,
                    Destination::Manual,
                ] {
                    let blocked = service.dispatch(1, &warning, destination, 2).unwrap();
                    assert_eq!(blocked.decision.revision, Some(revision));
                    assert_eq!(blocked.decision.verdict, Verdict::BlockRisk(risk));
                    assert_eq!(blocked.attempts, 0);
                    assert!(matches!(
                        service.start(1, &warning, destination, 3),
                        Err(StartError::Denied(result)) if result == blocked
                    ));
                }
            }
            assert!(recorder.0.lock().unwrap().is_empty());
            let next = service.commit(1, Origin::Journal, mode, TEMPORARY);
            assert_eq!(service.settings(1, &next).unwrap().source, Scope::Site);
            assert!(!service.configure(1, &warning, Scope::Profile, Some(Level::Enhanced)));
            let stale = service
                .dispatch(1, &warning, Destination::Media, 4)
                .unwrap();
            assert_eq!(
                (stale.attempts, stale.decision.verdict),
                (0, Verdict::InvalidContext)
            );
            let allowed = service.dispatch(1, &next, Destination::Tracker, 5).unwrap();
            assert_eq!(allowed.decision.verdict, Verdict::Paused);
            assert_eq!(*recorder.0.lock().unwrap(), [(Destination::Tracker, 5)]);
        }
    }
}

#[test]
fn home_and_warnings_refuse_all_tab_and_site_edits() {
    for site in [-1, 5, 6, 7] {
        for scope in ["tab", "site"] {
            for value in ["pause", "essential", "balanced", "enhanced", "reset"] {
                let recorder = Recorder::default();
                let mut panel = Panel::new(recorder.clone()).unwrap();
                panel.command("0 init").unwrap();
                panel.command(&format!("1 open {site} 3")).unwrap();
                let rejected = panel
                    .command(&format!("2 set {scope} {value}"))
                    .unwrap_err();
                assert_eq!(rejected.kind(), ErrorKind::InvalidInput);
                assert_eq!(
                    panel.command("2 select 1").unwrap_err().kind(),
                    ErrorKind::BrokenPipe
                );
                assert!(recorder.0.lock().unwrap().is_empty());
            }
        }
    }
}

#[test]
fn warning_snapshots_never_send_or_retain_a_tab_pause() {
    for (site, risk) in WARNINGS {
        let recorder = Recorder::default();
        let mut panel = Panel::new(recorder.clone()).unwrap();
        let home = panel.command("0 init").unwrap();
        assert_eq!(
            (home.site, home.risk, home.blocked, home.cosmetic),
            (-1, None, 0, 0)
        );
        let ordinary = panel.command("1 select 2").unwrap();
        assert_eq!(
            (ordinary.site, ordinary.blocked, ordinary.cosmetic),
            (0, 3, 1)
        );
        let paused = panel.command("2 set tab pause").unwrap();
        assert_eq!((paused.blocked, paused.cosmetic), (1, 0));
        let warning = panel.command(&format!("3 navigate {site}")).unwrap();
        assert_eq!(
            (warning.id, warning.site, warning.risk),
            (2, site, Some(risk))
        );
        assert_eq!((warning.blocked, warning.cosmetic), (1, 0));
        assert_eq!(warning.settings.tab, None);
        let edited = panel.command("4 set profile enhanced").unwrap();
        assert_eq!(edited.settings.level, Level::Enhanced);
        assert_eq!(
            (edited.risk, edited.blocked, edited.cosmetic),
            (Some(risk), 1, 0)
        );
        let selected = panel.command("5 select 2").unwrap();
        assert_eq!(selected.risk, Some(risk));
        let back = panel.command("6 navigate 0").unwrap();
        assert_eq!((back.risk, back.blocked, back.cosmetic), (None, 3, 2));
        assert_eq!(
            *recorder.0.lock().unwrap(),
            [
                (Destination::Media, 2),
                (Destination::Media, 3),
                (Destination::Tracker, 3),
                (Destination::Beacon, 3),
                (Destination::Media, 7),
            ]
        );
    }
}

#[test]
fn tabs_share_only_configured_scopes_and_keep_monotonic_ids_through_last_close() {
    let mut panel = Panel::new(Recorder::default()).unwrap();
    let first = panel.command("0 init").unwrap();
    assert_eq!((first.seq, first.id, first.context), (1, 1, 0));
    let mail = panel.command("1 select 3").unwrap();
    assert_eq!((mail.id, mail.site, mail.context), (3, 1, 2));
    panel.command("2 set container enhanced").unwrap();
    panel.command("3 set site pause").unwrap();
    let agenda = panel.command("4 select 4").unwrap();
    assert_eq!(
        (agenda.site, agenda.context, agenda.settings.level),
        (2, 2, Level::Enhanced)
    );
    let other = panel.command("5 open 1 2").unwrap();
    assert_eq!((other.id, other.settings.level), (5, Level::Pause));
    let temporary = panel.command("6 open 1 3").unwrap();
    assert_eq!(
        (temporary.id, temporary.settings.level),
        (6, Level::Balanced)
    );
    panel.command("7 set container essential").unwrap();
    let separate = panel.command("8 open 1 3").unwrap();
    assert_eq!((separate.id, separate.settings.level), (7, Level::Balanced));
    for id in 1..=6 {
        let selected = panel.command(&format!("{} close {id} 0", id + 8)).unwrap();
        assert_eq!(selected.id, 7);
    }
    let fresh = panel.command("15 close 7 3").unwrap();
    assert_eq!((fresh.id, fresh.site, fresh.context), (8, -1, 3));
    assert_eq!(fresh.settings.level, Level::Balanced);
    assert_eq!(
        panel.command("16 select 7").unwrap_err().kind(),
        ErrorKind::InvalidInput
    );
}

#[test]
fn tab_limit_rejects_excess_and_close_frees_a_slot() {
    let mut panel = Panel::new(Recorder::default()).unwrap();
    panel.command("0 init").unwrap();
    for seq in 1..=8 {
        let added = panel.command(&format!("{seq} open -1 0")).unwrap();
        assert_eq!(added.id, seq + 4);
    }
    assert_eq!(panel.command("9 close 12 0").unwrap().id, 11);
    assert_eq!(panel.command("10 open -1 0").unwrap().id, 13);
    assert_eq!(
        panel.command("11 open -1 0").unwrap_err().kind(),
        ErrorKind::InvalidInput
    );
    assert_eq!(
        panel.command("11 close 13 0").unwrap_err().kind(),
        ErrorKind::BrokenPipe
    );
}

#[test]
fn malformed_replayed_stale_and_out_of_range_commands_close_the_session() {
    for bad in [
        "",
        "0 init",
        "0 select 2",
        "2 select 2",
        "1 init",
        "1 select 5",
        "1 select 0",
        "1 select +2",
        "1 select 02",
        "1 select 4294967296",
        "1 open -2 0",
        "1 open 8 0",
        "1 open 1 4",
        "1 open 5 2147483648",
        "1 navigate 127",
        "1 navigate -128",
        "1 navigate -0",
        "1 navigate 05",
        "1 navigate +5",
        "1 navigate 5 extra",
        "1 close 2 1",
        "1 close 5 0",
        "1 set profile pause",
        "1 set container pause",
        "1 set context enhanced",
        "1 set profile other",
        "1  select 2",
        "1 select 2\0",
        "1 select 2\n",
        "1 select \u{00a0}2",
        &"a".repeat(MAX_COMMAND + 1),
    ] {
        let recorder = Recorder::default();
        let mut panel = Panel::new(recorder.clone()).unwrap();
        panel.command("0 init").unwrap();
        assert_eq!(
            panel.command(bad).unwrap_err().kind(),
            ErrorKind::InvalidInput
        );
        assert_eq!(
            panel.command("1 select 2").unwrap_err().kind(),
            ErrorKind::BrokenPipe
        );
        assert!(recorder.0.lock().unwrap().is_empty());
    }
}

#[test]
fn failed_transport_cannot_be_retried_or_misreported_as_a_block() {
    struct Failure;
    impl Transport for Failure {
        type Error = ();
        fn exchange(&mut self, _: Destination, _: u32) -> Result<Response, ()> {
            Err(())
        }
    }
    let mut panel = Panel::new(Failure).unwrap();
    panel.command("0 init").unwrap();
    assert_eq!(
        panel.command("1 select 2").unwrap_err().kind(),
        ErrorKind::InvalidData
    );
    assert_eq!(
        panel.command("2 navigate 5").unwrap_err().kind(),
        ErrorKind::BrokenPipe
    );
}
