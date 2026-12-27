//! One private channel per fixed raster worker. The trusted controller binds
//! the tab, document and frame origin before launch. The worker can only ask
//! for the three synthetic slots. It cannot supply network jobs or decisions.

use crate::network::Dispatch;
use crate::raster::{grants, verify_tile};
use crate::{Destination, Document, Origin};
use std::io::{self, ErrorKind, Read, Write};
use std::net::Shutdown;
use std::os::fd::OwnedFd;
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::time::{Duration, Instant};
use std::{env, thread};

pub const SLOTS: [Destination; 3] = [
    Destination::Media,
    Destination::Tracker,
    Destination::Manual,
];
const LIMIT: Duration = Duration::from_secs(2);

fn check(pass: bool) -> io::Result<()> {
    pass.then_some(())
        .ok_or(io::Error::other("Unexpected frame result"))
}

struct Binding {
    tab: u64,
    top: Document,
    generation: u8,
    site: u8,
    next: u8,
}

impl Binding {
    fn new(tab: u64, top: &Document, generation: u8, site: Origin) -> io::Result<Self> {
        check(generation != 0)?;
        Ok(Self {
            tab,
            top: top.clone(),
            generation,
            site: match site {
                Origin::Journal => b'J',
                Origin::Studio => b'S',
                Origin::Home
                | Origin::Warning(_)
                | Origin::Mail
                | Origin::Agenda
                | Origin::Notes => return Err(io::ErrorKind::InvalidInput.into()),
            },
            next: 1,
        })
    }

    fn matches(&self, frame: &[u8]) -> bool {
        self.next <= 16 && frame == [self.generation, self.site, self.next, b'M', b'T', b'X']
    }

    fn accept(&mut self, frame: &[u8]) -> io::Result<()> {
        check(self.matches(frame))?;
        self.next += 1;
        Ok(())
    }
}

/// A channel permits one outstanding frame. Abandoning a request permanently
/// retires its channel. Only a complete, validated tile permits another request.
pub struct Worker {
    child: Child,
    pipe: UnixStream,
    binding: Binding,
    ready: bool,
}

impl Drop for Worker {
    fn drop(&mut self) {
        if !matches!(self.child.try_wait(), Ok(Some(_))) {
            let _ = self.child.kill();
            let _ = self.wait(Instant::now() + LIMIT);
        }
    }
}

impl Worker {
    /// Only the two trusted lab drivers may resolve the sandbox helper.
    pub fn launch(tab: u64, top: &Document, generation: u8, site: Origin) -> io::Result<Self> {
        let cwd = env::current_dir()?;
        let exe = env::current_exe()?;
        check(
            exe == cwd.join("target/x86_64-unknown-linux-gnu/debug/render_lab")
                || (exe == Path::new("/network") && cwd == Path::new("/")),
        )?;
        let binding = Binding::new(tab, top, generation, site)?;
        let (mut pipe, remote) = UnixStream::pair()?;
        pipe.set_write_timeout(Some(LIMIT))?;
        pipe.write_all(&[binding.generation, binding.site])?;
        let child = Command::new("/usr/bin/python3")
            .arg("-I")
            .arg(cwd.join("tools/render_sandbox.py"))
            .env_clear()
            .stdin(OwnedFd::from(remote.try_clone()?))
            .stdout(OwnedFd::from(remote))
            .stderr(Stdio::null())
            .spawn()?;
        Ok(Self {
            child,
            pipe,
            binding,
            ready: true,
        })
    }

    /// Check the envelope format for negative controls. Matching public tags
    /// alone never authorizes a request.
    pub fn matches_next(&self, frame: &[u8]) -> bool {
        self.ready && self.binding.matches(frame)
    }

    pub fn request(&mut self) -> io::Result<Pending<'_>> {
        check(self.ready && self.binding.next <= 16)?;
        self.ready = false;
        self.check_quiet()?;
        self.pipe.write_all(&[self.binding.next])?;
        let frame = receive::<6>(&mut self.pipe)?;
        self.binding.accept(&frame)?;
        self.check_quiet()?;
        Ok(Pending {
            worker: self,
            live: true,
        })
    }

    fn check_quiet(&mut self) -> io::Result<()> {
        check(self.child.try_wait()?.is_none())?;
        quiet(&mut self.pipe)
    }

    /// Terminate cleanly or exercise a deliberate exit between frames.
    pub fn finish(mut self, crash: bool) -> io::Result<()> {
        check(self.ready)?;
        self.check_quiet()?;
        self.pipe.write_all(&[if crash { 255 } else { 0 }])?;
        self.reap(if crash { 42 } else { 0 })
    }

    fn reap(&mut self, code: i32) -> io::Result<()> {
        let deadline = Instant::now() + LIMIT;
        self.pipe.set_read_timeout(Some(LIMIT))?;
        check(self.pipe.read(&mut [0])? == 0)?;
        check(self.wait(deadline)?.code() == Some(code))
    }

    fn wait(&mut self, deadline: Instant) -> io::Result<ExitStatus> {
        // EOF can slightly precede process exit. Recheck promptly once, then
        // back off so a slow exit cannot generate a tight polling loop.
        let mut delay = Duration::from_millis(1);
        loop {
            if let Some(status) = self.child.try_wait()? {
                return Ok(status);
            }
            check(Instant::now() < deadline)?;
            thread::sleep(delay);
            delay = Duration::from_millis(5);
        }
    }
}

// A fixed-size response must be followed by silence, never EOF or another
// unsolicited frame. Recheck before each grant instead of polling in a loop.
fn quiet(pipe: &mut UnixStream) -> io::Result<()> {
    pipe.set_nonblocking(true)?;
    let result = pipe.read(&mut [0]);
    pipe.set_nonblocking(false)?;
    check(matches!(result, Err(error) if error.kind() == ErrorKind::WouldBlock))
}

#[must_use]
pub struct Pending<'a> {
    worker: &'a mut Worker,
    live: bool,
}

impl Pending<'_> {
    pub fn tab(&self) -> u64 {
        self.worker.binding.tab
    }

    pub fn document(&self) -> &Document {
        &self.worker.binding.top
    }

    /// Check before dispatch and after waiting for a completion. A failed
    /// check permanently revokes this request, even if the caller retries.
    pub fn check_live(&mut self) -> io::Result<()> {
        check(self.live)?;
        self.live = false;
        self.worker.check_quiet()?;
        self.live = true;
        Ok(())
    }

    /// The trusted controller supplies completed dispatches for this request
    /// in SLOTS order. Public decision fields are consistency checks only.
    pub fn paint(mut self, results: [Dispatch; 3]) -> io::Result<[u8; 64]> {
        let mask = grants(results)?;
        self.check_live()?;
        self.worker.pipe.write_all(&[mask])?;
        let tile = receive::<64>(&mut self.worker.pipe)?;
        self.worker.check_quiet()?;
        verify_tile(&tile, self.worker.binding.site, mask)?;
        self.worker.ready = true;
        Ok(tile)
    }

    /// Deny the pending frame without sending any grant.
    pub fn deny(self) -> io::Result<()> {
        self.worker.pipe.shutdown(Shutdown::Write)?;
        self.worker.reap(1)
    }

    /// Test a renderer that exits after requesting resources, before a grant.
    pub fn crash(&mut self) -> io::Result<()> {
        self.check_live()?;
        // Observe actual EOF. The next liveness check must detect the exit.
        self.worker.pipe.write_all(&[255])?;
        self.worker.reap(42)
    }
}

fn receive<const SIZE: usize>(pipe: &mut UnixStream) -> io::Result<[u8; SIZE]> {
    let deadline = Instant::now() + LIMIT;
    collect(|buffer| {
        let left = deadline
            .checked_duration_since(Instant::now())
            .ok_or(ErrorKind::TimedOut)?;
        pipe.set_read_timeout(Some(left))?;
        let count = pipe.read(buffer)?;
        check(Instant::now() <= deadline)?;
        Ok(count)
    })
}

fn collect<const SIZE: usize>(
    mut read: impl FnMut(&mut [u8]) -> io::Result<usize>,
) -> io::Result<[u8; SIZE]> {
    let mut buffer = [0; SIZE];
    let mut offset = 0;
    while offset < SIZE {
        let count = read(&mut buffer[offset..])?;
        check(count != 0 && count <= SIZE - offset)?;
        offset += count;
    }
    Ok(buffer)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Broker, Mode, Verdict};

    fn results(broker: &Broker, binding: &Binding) -> [Dispatch; 3] {
        SLOTS.map(|destination| {
            let decision = broker.decide(binding.tab, &binding.top, destination);
            Dispatch {
                attempts: u8::from(decision.allows()),
                decision,
            }
        })
    }

    #[test]
    fn local_interstitials_cannot_launch_a_site_renderer_or_grant_a_tile() {
        let broker = Broker::default();
        broker.install(1, b"tracker\n").unwrap();
        for risk in [
            crate::Risk::Suspicious,
            crate::Risk::Malicious,
            crate::Risk::Disclosure,
        ] {
            let origin = Origin::Warning(risk);
            let doc = broker.commit(1, origin, Mode::Regular, 0);
            assert!(Binding::new(1, &doc, 1, origin).is_err());
            let frame = Binding::new(1, &doc, 1, Origin::Journal).unwrap();
            assert!(grants(results(&broker, &frame)).is_err());
        }
    }

    #[test]
    fn only_a_current_frame_on_its_live_channel_can_request_the_fixed_slots() {
        let broker = Broker::default();
        let top = broker.commit(1, Origin::Journal, Mode::Regular, 0);
        assert!(Binding::new(1, &top, 0, Origin::Studio).is_err());
        let mut frame = Binding::new(1, &top, 2, Origin::Studio).unwrap();
        let valid = b"\x02S\x01MTX";
        assert!(grants(results(&broker, &frame)).is_err());
        broker.install(1, b"tracker\n").unwrap();
        for bad in [
            &b"\x01J\x01MTX"[..],
            b"\x02J\x01MTX",
            b"\x02S\x02MTX",
            b"\x02S\x01MT",
            b"\x02S\x01MTXX",
            b"\x02S\x01MTA",
        ] {
            assert!(frame.accept(bad).is_err());
        }
        frame.accept(valid).unwrap();
        assert_eq!(grants(results(&broker, &frame)).unwrap(), 1);
        assert!(frame.accept(valid).is_err());
        assert!(broker.pause(1, &top, true));
        frame.accept(b"\x02S\x02MTX").unwrap();
        assert_eq!(grants(results(&broker, &frame)).unwrap(), 3);
        broker.commit(1, Origin::Journal, Mode::Private, 1);
        frame.accept(b"\x02S\x03MTX").unwrap();
        assert!(grants(results(&broker, &frame)).is_err());
        for i in 4..=16 {
            frame.accept(&[2, b'S', i, b'M', b'T', b'X']).unwrap();
        }
        assert!(frame.accept(b"\x02S\x11MTX").is_err());
    }

    #[test]
    fn only_coherent_successful_dispatches_can_paint() {
        let broker = Broker::default();
        let doc = broker.commit(7, Origin::Studio, Mode::Private, 2);
        broker.install(5, b"tracker\n").unwrap();
        let frame = Binding::new(7, &doc, 1, Origin::Studio).unwrap();
        let normal = results(&broker, &frame);
        for slot in 0..3 {
            let mut bad = normal;
            bad[slot].decision.revision = Some(6);
            assert!(grants(bad).is_err());
            bad[slot].decision.revision = None;
            assert!(grants(bad).is_err());
            bad[slot] = normal[slot];
            bad[slot].attempts = 1 - bad[slot].attempts;
            assert!(grants(bad).is_err());
        }
        let mut redirect = normal;
        for attempts in 1..=4 {
            redirect[0].attempts = attempts;
            assert_eq!(grants(redirect).unwrap(), 1);
        }
        redirect[0].attempts = 5;
        assert!(grants(redirect).is_err());
        let mut paused = normal;
        paused[1].decision.verdict = Verdict::Paused;
        assert!(grants(paused).is_err());
        paused[1].attempts = 1;
        assert_eq!(grants(paused).unwrap(), 3);
        paused[2] = paused[1];
        assert!(grants(paused).is_err());
    }

    #[test]
    fn pending_pipe_rejects_unsolicited_bytes_and_detects_worker_loss() {
        let (mut owner, mut worker) = UnixStream::pair().unwrap();
        quiet(&mut owner).unwrap();
        worker.write_all(b"\x02S\x01MTX!").unwrap();
        assert_eq!(&receive::<6>(&mut owner).unwrap(), b"\x02S\x01MTX");
        assert!(quiet(&mut owner).is_err());
        drop(worker);
        assert!(quiet(&mut owner).is_err());
    }

    #[test]
    fn partial_response_never_completes_a_tile() {
        for len in 0..64 {
            let mut partial = &[1; 64][..len];
            assert!(collect::<64>(|buf| partial.read(buf)).is_err());
        }
        let mut complete = &[1; 64][..];
        assert_eq!(
            collect::<64>(|buf| complete.read(&mut buf[..1])).unwrap(),
            [1; 64]
        );
        assert!(collect::<64>(|_| Ok(65)).is_err());
    }

    #[test]
    fn verify_every_pixel_before_publication() {
        let mut tile = [b'J'; 64];
        for row in tile.chunks_exact_mut(8).skip(1).take(6) {
            row[1..5].fill(b'M');
        }
        verify_tile(&tile, b'J', 1).unwrap();
        assert!(verify_tile(&tile, b'J', 3).is_err());
        assert!(verify_tile(&tile, b'S', 1).is_err());
        for index in 0..64 {
            let mut invalid = tile;
            invalid[index] = b'X';
            assert!(verify_tile(&invalid, b'J', 1).is_err());
        }
    }
}
