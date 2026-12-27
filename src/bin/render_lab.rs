//! Trusted single-threaded controller for two bounded synthetic scenes.
#![forbid(unsafe_code)]

#[cfg(any(unix, windows))]
use std::convert::Infallible;
#[cfg(any(unix, windows))]
use std::{env, io};
#[cfg(any(unix, windows))]
use wardencore::network::{NetworkService, Response, Transport};
#[cfg(unix)]
use wardencore::render::{Worker, SLOTS};
#[cfg(any(unix, windows))]
use wardencore::{Destination, Mode, Origin, Verdict};

#[cfg(any(unix, windows))]
fn check(pass: bool) -> io::Result<()> {
    pass.then_some(())
        .ok_or(io::Error::other("Unexpected frame result"))
}

// This standalone regression exercises the shared channel without network I/O.
#[cfg(any(unix, windows))]
struct Local;

#[cfg(any(unix, windows))]
impl Transport for Local {
    type Error = Infallible;

    fn exchange(&mut self, _: Destination, _: u32) -> Result<Response, Infallible> {
        Ok(Response::Delivered)
    }
}

#[cfg(unix)]
fn paint(
    worker: &mut Worker,
    service: &mut NetworkService<Local>,
    paused: bool,
) -> io::Result<[u8; 64]> {
    let request = worker.request()?;
    let mut slot = |destination| {
        service
            .dispatch(request.tab(), request.document(), destination, 0)
            .map_err(|_| io::Error::other("Local dispatch failed"))
    };
    let results = [slot(SLOTS[0])?, slot(SLOTS[1])?, slot(SLOTS[2])?];
    check((results[1].decision.verdict == Verdict::Paused) == paused)?;
    request.paint(results)
}

#[cfg(unix)]
fn run() -> io::Result<()> {
    check(env::args_os().count() == 1)?;
    let mut service = NetworkService::new(Local);
    check(service.install(1, b"tracker\n").is_ok())?;
    let top = service.commit(1, Origin::Journal, Mode::Regular, 0);
    let mut page = Worker::launch(1, &top, 1, Origin::Journal)?;
    let mut frame = Worker::launch(1, &top, 2, Origin::Studio)?;
    let mut composite = paint(&mut page, &mut service, false)?;
    let embedded = paint(&mut frame, &mut service, false)?;
    for y in 0..4 {
        composite[8 * y + 4..8 * y + 8].copy_from_slice(&embedded[8 * y..8 * y + 4]);
    }
    check(&composite[..8] == b"JJJJSSSS" && &composite[8..16] == b"JMMMSMMM")?;

    frame.finish(true)?;
    check(service.pause(1, &top, true))?;
    paint(&mut page, &mut service, true)?;
    let mut replacement = Worker::launch(1, &top, 3, Origin::Studio)?;
    check(!replacement.matches_next(b"\x02S\x01MTX"))?;
    paint(&mut replacement, &mut service, true)?;

    // The top-level commit revokes both channels, including the embedded frame.
    let next = service.commit(1, Origin::Studio, Mode::Regular, 0);
    for mut old in [page, replacement] {
        let request = old.request()?;
        for slot in SLOTS {
            let denied = service
                .dispatch(request.tab(), request.document(), slot, 0)
                .map_err(|_| io::Error::other("Local dispatch failed"))?;
            check(denied.decision.verdict == Verdict::InvalidContext && denied.attempts == 0)?;
        }
        request.deny()?;
    }
    let mut current = Worker::launch(1, &next, 4, Origin::Studio)?;
    paint(&mut current, &mut service, false)?;
    current.finish(false)?;
    check(service.close(1, &next))
}

#[cfg(windows)]
#[path = "../../tools/windows_render.rs"]
mod windows;
#[cfg(windows)]
use windows::run;

#[cfg(any(unix, windows))]
fn main() {
    if run().is_err() {
        eprintln!("Renderer lab failed");
        std::process::exit(1);
    }
    #[cfg(unix)]
    println!("renderers=4 raster=8x8 composed=1 restored=1 stale=3 cross-origin=ok");
}

#[cfg(not(any(unix, windows)))]
fn main() -> std::process::ExitCode {
    eprintln!("No renderer isolation lab on this platform");
    std::process::ExitCode::FAILURE
}
