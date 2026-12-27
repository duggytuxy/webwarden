//! Stable snapshot fields shared by the two local pipe protocols.
use crate::controls::View;
use crate::{Level, Risk, Scope};
use std::io::{self, Write};

fn code(level: Option<Level>) -> &'static str {
    match level {
        Some(Level::Pause) => "0",
        Some(Level::Essential) => "1",
        Some(Level::Balanced) => "2",
        Some(Level::Enhanced) => "3",
        None => "null",
    }
}

// Closed vocabulary with numeric identifiers only. No strings from the page.
pub fn write_snapshot(out: &mut impl Write, view: &View) -> io::Result<()> {
    let v = view.settings;
    let source = match v.source {
        Scope::Tab => "tab",
        Scope::Site => "site",
        Scope::Container => "container",
        Scope::Profile => "profile",
    };
    let risk = match view.risk {
        None => "none",
        Some(Risk::Suspicious) => "suspicious",
        Some(Risk::Malicious) => "malicious",
        Some(Risk::Disclosure) => "disclosure",
    };
    write!(
        out,
        concat!(
            r#"{{"seq":{},"id":{},"site":{},"context":{},"tabLevel":{},"siteLevel":{},"containerLevel":{},"#,
            r#""profile":{},"level":{},"source":"{}","risk":"{}","blocked":{},"cosmetic":{},"siteChoice":{},"containerChoice":{}}}"#
        ),
        view.seq,
        view.id,
        view.site,
        view.context,
        code(v.tab),
        code(v.site),
        code(v.container),
        code(Some(v.profile)),
        code(Some(v.level)),
        source,
        risk,
        view.blocked,
        view.cosmetic,
        code(Some(v.site_choice())),
        code(Some(v.container_choice()))
    )
}
