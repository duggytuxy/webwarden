#![forbid(unsafe_code)]

use wardencore::{
    Broker, Destination::*, Level::*, Mode::*, Origin::*, Scope::*, Settings, Verdict::*, TEMPORARY,
};

const DEFAULT: Settings = Settings {
    tab: None,
    site: None,
    container: None,
    profile: Balanced,
    level: Balanced,
    source: Profile,
};

#[test]
fn clearing_an_override_reveals_the_current_value_of_the_next_scope() {
    let broker = Broker::default();
    let doc = broker.commit(1, Journal, Regular, 12);
    let sibling = broker.commit(2, Journal, Regular, 12);
    let other_site = broker.commit(3, Mail, Regular, 12);
    let other_container = broker.commit(4, Journal, Regular, 13);
    let private = broker.commit(5, Journal, Private, 12);
    assert_eq!(broker.settings(1, &doc), Some(DEFAULT));
    for (scope, value) in [
        (Tab, Balanced),
        (Site, Pause),
        (Container, Essential),
        (Profile, Enhanced),
    ] {
        assert!(broker.configure(1, &doc, scope, Some(value)));
    }
    let full = Settings {
        tab: Some(Balanced),
        site: Some(Pause),
        container: Some(Essential),
        profile: Enhanced,
        level: Balanced,
        source: Tab,
    };
    let current = broker.settings(1, &doc).unwrap();
    assert_eq!(current, full);
    assert_eq!(current.site_choice(), Pause);
    assert_eq!(current.container_choice(), Essential);
    let site = Settings {
        tab: None,
        level: Pause,
        source: Site,
        ..full
    };
    let container = Settings {
        site: None,
        level: Essential,
        source: Container,
        ..site
    };
    let profile = Settings {
        container: None,
        level: Enhanced,
        source: Profile,
        ..container
    };
    assert_eq!(broker.settings(2, &sibling), Some(site));
    assert_eq!(broker.settings(3, &other_site), Some(container));
    assert_eq!(broker.settings(4, &other_container), Some(profile));
    assert_eq!(container.site_choice(), Essential);
    assert_eq!(profile.site_choice(), Enhanced);
    assert_eq!(profile.container_choice(), Enhanced);
    assert_eq!(broker.settings(5, &private), Some(DEFAULT));
    for (scope, expected) in [
        (Tab, site),
        (Site, container),
        (Container, profile),
        (Profile, DEFAULT),
    ] {
        assert!(broker.configure(1, &doc, scope, None));
        assert_eq!(broker.settings(1, &doc), Some(expected));
        assert_eq!(broker.settings(2, &sibling), Some(expected));
        let fresh = broker.commit(6, Journal, Regular, 12);
        assert_eq!(broker.settings(6, &fresh), Some(expected));
    }
}

#[test]
fn pause_only_affects_listed_trackers_and_cannot_be_set_across_a_profile_or_container() {
    let broker = Broker::default();
    let doc = broker.commit(1, Notes, Private, 9);
    assert!(broker.configure(1, &doc, Site, Some(Pause)));
    assert_eq!(broker.decide(1, &doc, Tracker).verdict, Hold);
    broker.install(1, b"tracker\n").unwrap();
    assert_eq!(broker.decide(1, &doc, Beacon).verdict, Allow);
    broker.install(2, b"tracker\nbeacon\n").unwrap();
    for scope in [Profile, Container] {
        assert!(!broker.configure(1, &doc, scope, Some(Pause)));
    }
    for level in [Essential, Balanced, Enhanced, Pause] {
        assert!(broker.configure(1, &doc, Tab, Some(level)));
        let expected = if level == Pause { Paused } else { BlockTracker };
        for destination in [Tracker, Beacon] {
            assert_eq!(broker.decide(1, &doc, destination).verdict, expected);
        }
        assert_eq!(broker.decide(1, &doc, Manual).verdict, BlockManual);
        assert_eq!(broker.decide(1, &doc, Media).verdict, Allow);
    }
    assert!(broker.pause(1, &doc, false));
    assert_eq!(
        broker.settings(1, &doc),
        Some(Settings {
            site: Some(Pause),
            level: Pause,
            source: Site,
            ..DEFAULT
        })
    );
    assert_eq!(broker.decide(1, &doc, Tracker).verdict, Paused);
    assert_eq!(broker.decide(1, &doc, Manual).verdict, BlockManual);
}

#[test]
fn wrong_or_retired_handles_cannot_read_or_change_any_scope() {
    let broker = Broker::default();
    let old = broker.commit(1, Agenda, Regular, 1);
    assert!(broker.configure(1, &old, Tab, Some(Enhanced)));
    let current = broker.commit(1, Agenda, Regular, 1);
    let sibling = broker.commit(2, Agenda, Regular, 1);
    let foreign = Broker::default().commit(1, Agenda, Regular, 1);
    for handle in [&old, &sibling, &foreign] {
        assert_eq!(broker.settings(1, handle), None);
        for scope in [Tab, Site, Container, Profile] {
            assert!(!broker.configure(1, handle, scope, Some(Essential)));
            assert!(!broker.configure(1, handle, scope, None));
        }
        assert!(!broker.close(1, handle));
    }
    assert_eq!(
        broker.settings(1, &current),
        Some(Settings {
            tab: Some(Enhanced),
            level: Enhanced,
            source: Tab,
            ..DEFAULT
        })
    );
    assert!(broker.close(1, &current));
    assert_eq!(broker.settings(1, &current), None);
    let reused = broker.commit(1, Agenda, Regular, 1);
    assert!(!broker.configure(1, &current, Site, Some(Pause)));
    assert_eq!(broker.settings(1, &reused), Some(DEFAULT));
}

#[test]
fn a_site_pause_follows_only_its_exact_origin_in_its_original_container_and_mode() {
    let broker = Broker::default();
    broker.install(1, b"tracker\n").unwrap();
    let first = broker.commit(1, Mail, Regular, 4);
    assert!(broker.configure(1, &first, Site, Some(Pause)));
    assert!(broker.configure(1, &first, Tab, Some(Essential)));
    for site in [Home, Journal, Studio, Agenda, Notes] {
        let doc = broker.commit(1, site, Regular, 4);
        assert_eq!(broker.settings(1, &doc), Some(DEFAULT));
    }
    for (mode, id) in [(Regular, 5), (Private, 4), (Regular, TEMPORARY | 4)] {
        let doc = broker.commit(1, Mail, mode, id);
        assert_eq!(broker.decide(1, &doc, Tracker).verdict, BlockTracker);
    }
    let back = broker.commit(1, Mail, Regular, 4);
    assert_eq!(broker.decide(1, &back, Tracker).verdict, Paused);
    assert!(broker.close(1, &back));
    let new_tab = broker.commit(2, Mail, Regular, 4);
    assert_eq!(broker.settings(2, &new_tab).unwrap().source, Site);
}

#[test]
fn private_preferences_end_on_last_close_or_last_transition_to_regular() {
    for close in [true, false] {
        let broker = Broker::default();
        let regular = broker.commit(1, Journal, Regular, 4);
        assert!(broker.configure(1, &regular, Profile, Some(Essential)));
        let private = broker.commit(2, Journal, Private, 4);
        let another = broker.commit(3, Notes, Private, 7);
        assert!(broker.configure(2, &private, Profile, Some(Enhanced)));
        assert!(broker.configure(2, &private, Container, Some(Essential)));
        assert!(broker.configure(2, &private, Site, Some(Pause)));
        let snapshot = broker.settings(2, &private).unwrap();
        assert_eq!(broker.settings(3, &another).unwrap().level, Enhanced);
        assert!(broker.close(2, &private));
        let restored = broker.commit(3, Journal, Private, 4);
        assert_eq!(broker.settings(3, &restored), Some(snapshot));
        if close {
            assert!(broker.close(3, &restored));
        } else {
            let switched = broker.commit(3, Journal, Regular, 4);
            assert_eq!(broker.settings(3, &switched), broker.settings(1, &regular));
        }
        let fresh = broker.commit(2, Journal, Private, 4);
        assert_eq!(broker.settings(2, &fresh), Some(DEFAULT));
        assert_eq!(broker.settings(1, &regular).unwrap().level, Essential);
    }
}

#[test]
fn disposable_settings_end_only_after_the_last_tab_leaves_that_identity() {
    let broker = Broker::default();
    let id = TEMPORARY | 7;
    for mode in [Regular, Private] {
        let keeper = broker.commit(1, Home, mode, 7);
        assert!(broker.configure(1, &keeper, Profile, Some(Enhanced)));
        let baseline = broker.settings(1, &keeper);
        let first = broker.commit(2, Studio, mode, id);
        assert!(broker.configure(2, &first, Container, Some(Essential)));
        assert!(broker.configure(2, &first, Site, Some(Pause)));
        let away = broker.commit(2, Agenda, mode, id);
        assert_eq!(broker.settings(2, &away).unwrap().level, Essential);
        let second = broker.commit(3, Studio, mode, id);
        assert!(broker.close(2, &away));
        assert_eq!(broker.settings(3, &second).unwrap().level, Pause);
        assert_eq!(broker.settings(1, &keeper), baseline);
        let different = broker.commit(3, Studio, mode, id + 1);
        assert_eq!(broker.settings(3, &different), baseline);
        let reused = broker.commit(2, Studio, mode, id);
        assert_eq!(broker.settings(2, &reused), baseline);
        assert!(broker.configure(2, &reused, Site, Some(Pause)));
        assert!(broker.close(2, &reused));
        let reopened = broker.commit(2, Studio, mode, id);
        assert_eq!(broker.settings(2, &reopened), baseline);
    }
}

#[test]
fn reusing_a_disposable_number_across_modes_does_not_restore_or_delete_the_other_mode() {
    let broker = Broker::default();
    let id = TEMPORARY | 2;
    let regular = broker.commit(1, Mail, Regular, id);
    let private = broker.commit(2, Mail, Private, id);
    assert!(broker.configure(1, &regular, Site, Some(Pause)));
    assert!(broker.configure(2, &private, Container, Some(Enhanced)));
    let switched = broker.commit(1, Mail, Private, id);
    assert_eq!(broker.settings(1, &switched), broker.settings(2, &private));
    assert_eq!(broker.settings(1, &switched).unwrap().level, Enhanced);
    let reopened = broker.commit(1, Mail, Regular, id);
    assert_eq!(broker.settings(1, &reopened), Some(DEFAULT));
    assert_eq!(broker.settings(2, &private).unwrap().level, Enhanced);
}

#[test]
fn configured_container_limits_do_not_evict_permissions_or_cross_modes() {
    let broker = Broker::default();
    for id in 0..256 {
        let doc = broker.commit(1, Home, Regular, id);
        assert!(broker.configure(1, &doc, Container, Some(Enhanced)));
    }
    let overflow = broker.commit(1, Journal, Regular, 256);
    assert!(!broker.configure(1, &overflow, Site, Some(Pause)));
    assert!(!broker.configure(1, &overflow, Container, Some(Essential)));
    assert!(broker.configure(1, &overflow, Site, None));
    assert_eq!(broker.settings(1, &overflow), Some(DEFAULT));
    let private = broker.commit(2, Journal, Private, 256);
    assert!(broker.configure(2, &private, Container, Some(Essential)));
    let first = broker.commit(3, Studio, Regular, 0);
    assert_eq!(broker.settings(3, &first).unwrap().level, Enhanced);
    assert!(broker.configure(3, &first, Site, Some(Pause)));
    assert!(broker.configure(3, &first, Container, None));
    assert!(!broker.configure(1, &overflow, Site, Some(Pause)));
    assert!(broker.configure(3, &first, Site, None));
    assert!(broker.configure(1, &overflow, Site, Some(Pause)));
}

#[test]
fn exceeding_the_live_tab_limit_grants_no_authority_and_close_restores_capacity() {
    let broker = Broker::default();
    broker.install(1, b"tracker\n").unwrap();
    for tab in 0..1024 {
        let doc = broker.commit(tab, Journal, Regular, 0);
        assert!(broker.settings(tab, &doc).is_some());
    }
    let overflow = broker.commit(1024, Journal, Regular, 0);
    assert_eq!(
        broker.decide(1024, &overflow, Media).verdict,
        InvalidContext
    );
    assert!(!broker.configure(1024, &overflow, Site, Some(Pause)));
    let replacement = broker.commit(0, Studio, Private, 0);
    assert!(broker.close(0, &replacement));
    let fresh = broker.commit(1024, Journal, Regular, 0);
    assert_eq!(broker.settings(1024, &fresh), Some(DEFAULT));
    assert_eq!(broker.settings(1024, &overflow), None);
}
