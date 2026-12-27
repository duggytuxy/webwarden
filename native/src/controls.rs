//! Exercise the same panel commands as the local UI against the isolated
//! TLS receiver. The untrusted renderer has no route to this interface.
use crate::{check, Https};
use std::io;
use wardencore::controls::Panel;
use wardencore::Level::{Balanced, Enhanced, Essential, Pause};
use wardencore::Scope::{Container, Profile, Site, Tab};

pub fn run(transport: Https) -> io::Result<()> {
    let mut panel = Panel::new(transport)?;
    // The receiver checks the peer, sequence and withheld requests separately.
    let steps = [
        ("init", Balanced, Profile, 0),
        ("select 3", Balanced, Profile, 3),
        ("set container enhanced", Enhanced, Container, 3),
        ("select 4", Enhanced, Container, 3),
        ("set site pause", Pause, Site, 1),
        ("open 2 2", Pause, Site, 1),
        ("set tab essential", Essential, Tab, 3),
        ("select 4", Pause, Site, 1),
        ("open 2 1", Balanced, Profile, 3),
        ("select 5", Essential, Tab, 3),
        ("set tab reset", Pause, Site, 1),
        ("set site reset", Enhanced, Container, 3),
        ("select 4", Enhanced, Container, 3),
        ("select 6", Balanced, Profile, 3),
        ("set profile essential", Essential, Profile, 3),
        ("select 3", Enhanced, Container, 3),
        ("set container reset", Essential, Profile, 3),
        ("navigate 5", Essential, Profile, 1),
        ("navigate 6", Essential, Profile, 1),
        ("navigate 7", Essential, Profile, 1),
        ("navigate 0", Essential, Profile, 3),
    ];
    for (i, (command, level, source, blocked)) in steps.iter().enumerate() {
        let view = panel.command(&format!("{i} {command}"))?;
        check(
            view.seq as usize == i + 1
                && view.settings.level == *level
                && view.settings.source == *source
                && view.blocked == *blocked,
        )?;
    }
    println!("controls={} recovery=ok", steps.len());
    Ok(())
}
