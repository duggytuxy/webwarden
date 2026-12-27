//! Windows-only driver for the fixed-site raster lab. Only this process holds
//! document handles. The supervisor never grants access to the host listener.
use super::{check, env, io, Destination, Local, Mode, NetworkService, Origin, Verdict};
use std::io::{Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::path::{Component, Path, PathBuf, Prefix};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};
use wardencore::{raster, Document};

const SLOTS: [Destination; 3] = [
    Destination::Media,
    Destination::Tracker,
    Destination::Manual,
];

fn empty(listener: &TcpListener) -> io::Result<()> {
    check(matches!(listener.accept(), Err(e) if e.kind() == io::ErrorKind::WouldBlock))
}

// Check the actual receiver endpoint and the connecting socket, including
// the ephemeral source port. A missing listener can never satisfy a test.
fn control(listener: &TcpListener, address: SocketAddr) -> io::Result<()> {
    empty(listener)?;
    let source = TcpStream::connect_timeout(&address, Duration::from_secs(2))?;
    let start = Instant::now();
    loop {
        check(start.elapsed() < Duration::from_secs(2))?;
        match listener.accept() {
            Ok((client, peer)) => {
                check(peer == source.local_addr()? && client.local_addr()? == address)?;
                return empty(listener);
            }
            Err(e) if e.kind() == io::ErrorKind::WouldBlock => {
                thread::sleep(Duration::from_millis(1))
            }
            Err(e) => return Err(e),
        }
    }
}

// Only a single reader touches the supervisor pipe. The supervisor bounds
// worker I/O. This outer deadline also covers a stalled profile or startup.
struct Replies {
    bytes: Receiver<u8>,
    reader: Option<JoinHandle<io::Result<()>>>,
}

impl Replies {
    fn start(child: &mut Child) -> io::Result<Self> {
        let mut output = child.stdout.take().ok_or(io::ErrorKind::BrokenPipe)?;
        let (sender, bytes) = mpsc::sync_channel(64);
        let reader = thread::Builder::new().spawn(move || {
            let mut chunk = [0; 64];
            loop {
                let n = output.read(&mut chunk)?;
                if n == 0 {
                    return Ok(());
                }
                for &byte in &chunk[..n] {
                    sender
                        .try_send(byte)
                        .map_err(|_| io::ErrorKind::InvalidData)?;
                }
            }
        })?;
        Ok(Self {
            bytes,
            reader: Some(reader),
        })
    }

    fn read<const N: usize>(&self) -> io::Result<[u8; N]> {
        let until = Instant::now() + Duration::from_secs(10);
        let mut reply = [0; N];
        for byte in &mut reply {
            let left = until
                .checked_duration_since(Instant::now())
                .ok_or(io::ErrorKind::TimedOut)?;
            *byte = self.bytes.recv_timeout(left).map_err(|err| match err {
                RecvTimeoutError::Disconnected => io::ErrorKind::UnexpectedEof,
                RecvTimeoutError::Timeout => io::ErrorKind::TimedOut,
            })?;
        }
        Ok(reply)
    }

    fn finished(&mut self) -> io::Result<()> {
        check(matches!(
            self.bytes.recv_timeout(Duration::from_secs(2)),
            Err(RecvTimeoutError::Disconnected)
        ))?;
        self.reader
            .take()
            .ok_or(io::ErrorKind::BrokenPipe)?
            .join()
            .map_err(|_| io::ErrorKind::Other)?
    }
}

fn local_path(path: &Path) -> bool {
    path.is_absolute()
        && matches!(path.components().next(),
        Some(Component::Prefix(prefix)) if matches!(prefix.kind(), Prefix::Disk(_) | Prefix::VerbatimDisk(_)))
}

struct Worker {
    replies: Option<Replies>,
    child: Child,
    pid: u32,
    tab: u64,
    document: Document,
    generation: u8,
    site: u8,
    next: u8,
    pending: bool,
    silent: bool,
}

impl Drop for Worker {
    fn drop(&mut self) {
        self.child.stdin.take();
        if !matches!(self.child.try_wait(), Ok(Some(_))) && self.wait().is_err() {
            let _ = self.child.kill();
            let _ = self.wait();
        }
    }
}

impl Worker {
    fn launch(tab: u64, doc: &Document, generation: u8, site: Origin) -> io::Result<Self> {
        check(generation != 0)?;
        let site = match site {
            Origin::Journal => b'J',
            Origin::Studio => b'S',
            _ => return Err(io::ErrorKind::InvalidInput.into()),
        };
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
        listener.set_nonblocking(true)?;
        let address = listener.local_addr()?;
        check(address.port() >= 49152)?;
        control(&listener, address)?;

        let directory = env::current_exe()?
            .parent()
            .ok_or(io::ErrorKind::InvalidInput)?
            .to_owned();
        let program = directory.join("windows_sandbox.exe");
        let system = PathBuf::from(env::var_os("SystemRoot").ok_or(io::ErrorKind::NotFound)?);
        let temp = env::temp_dir();
        let local = PathBuf::from(env::var_os("LOCALAPPDATA").ok_or(io::ErrorKind::NotFound)?);
        check(
            local_path(&directory)
                && local_path(&system)
                && local_path(&temp)
                && local_path(&local),
        )?;
        check(program.symlink_metadata()?.is_file())?;
        let child = Command::new(program)
            .current_dir(directory)
            .env_clear()
            .env("LOCALAPPDATA", local)
            .env("SystemRoot", &system)
            .env("PATH", system.join("System32"))
            .env("TEMP", &temp)
            .env("TMP", temp)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()?;
        let mut worker = Self {
            replies: None,
            child,
            pid: 0,
            tab,
            document: doc.clone(),
            generation,
            site,
            next: 1,
            pending: false,
            silent: false,
        };
        worker.replies = Some(Replies::start(&mut worker.child)?);
        let [lo, hi] = address.port().to_le_bytes();
        let start = Instant::now();
        worker.send(&[lo, hi, generation, site])?;
        worker.pid = u32::from_le_bytes(worker.read()?);
        check(worker.pid > 0 && worker.pid != worker.child.id())?;
        let [probe] = worker.read()?;
        worker.silent = match probe {
            b'D' => false,
            b'T' if start.elapsed() >= Duration::from_secs(1) => true,
            _ => return Err(io::ErrorKind::InvalidData.into()),
        };
        control(&listener, address)?;
        Ok(worker)
    }

    fn send(&mut self, data: &[u8]) -> io::Result<()> {
        check(self.child.try_wait()?.is_none())?;
        self.child
            .stdin
            .as_mut()
            .ok_or(io::ErrorKind::BrokenPipe)?
            .write_all(data)
    }

    fn read<const N: usize>(&mut self) -> io::Result<[u8; N]> {
        let bytes = self
            .replies
            .as_ref()
            .ok_or(io::ErrorKind::BrokenPipe)?
            .read()?;
        check(self.child.try_wait()?.is_none())?;
        Ok(bytes)
    }

    fn matches(&self, frame: &[u8]) -> bool {
        !self.pending
            && self.next <= 16
            && frame == [self.generation, self.site, self.next, b'M', b'T', b'X']
    }

    fn request(&mut self) -> io::Result<[u8; 6]> {
        check(!self.pending && self.next <= 16)?;
        self.send(&[self.next])?;
        let frame = self.read()?;
        check(self.matches(&frame))?;
        self.pending = true;
        self.next += 1;
        Ok(frame)
    }

    // One exclusive borrow covers authorization, grant and validation. A
    // renderer can name neither a destination nor a different document.
    fn paint(&mut self, service: &mut NetworkService<Local>, paused: bool) -> io::Result<[u8; 64]> {
        let request = self.request()?;
        let mut mask = 1;
        for destination in SLOTS {
            check(self.child.try_wait()?.is_none())?;
            let result = service
                .dispatch(self.tab, &self.document, destination, 0)
                .map_err(|_| io::Error::other("Local dispatch failed"))?;
            check(result.decision.revision == Some(1))?;
            match (destination, result.decision.verdict, result.attempts) {
                (Destination::Media, Verdict::Allow, 1)
                | (Destination::Manual, Verdict::BlockManual, 0)
                | (Destination::Tracker, Verdict::BlockTracker, 0) => (),
                (Destination::Tracker, Verdict::Paused, 1) => mask = 3,
                _ => return Err(io::ErrorKind::PermissionDenied.into()),
            }
        }
        check((mask == 3) == paused)?;
        self.send(&[mask])?;
        let tile = self.read()?;
        check(tile == raster::paint(self.site, mask)?)?;
        self.pending = false;
        check(!self.matches(&request))?;
        Ok(tile)
    }

    fn stale(mut self, service: &mut NetworkService<Local>) -> io::Result<()> {
        self.request()?;
        for slot in SLOTS {
            let denied = service
                .dispatch(self.tab, &self.document, slot, 0)
                .map_err(|_| io::Error::other("Stale dispatch failed"))?;
            check(denied.decision.verdict == Verdict::InvalidContext && denied.attempts == 0)?;
        }
        self.finish(false)
    }

    fn wait(&mut self) -> io::Result<()> {
        let start = Instant::now();
        while start.elapsed() < Duration::from_secs(8) {
            if let Some(status) = self.child.try_wait()? {
                return check(status.success());
            }
            thread::sleep(Duration::from_millis(5));
        }
        Err(io::ErrorKind::TimedOut.into())
    }

    fn finish(mut self, terminate: bool) -> io::Result<()> {
        check(!terminate || self.pending)?;
        self.send(&[if terminate { 255 } else { 0 }])?;
        self.wait()?;
        self.replies
            .as_mut()
            .ok_or(io::ErrorKind::BrokenPipe)?
            .finished()?;
        let input = self.child.stdin.as_mut().ok_or(io::ErrorKind::BrokenPipe)?;
        // ERROR_BROKEN_PIPE or ERROR_NO_DATA after the supervisor exited.
        check(
            input
                .write_all(&[3])
                .is_err_and(|e| matches!(e.raw_os_error(), Some(109 | 232))),
        )
    }
}

pub(super) fn run() -> io::Result<()> {
    check(env::args_os().count() == 1)?;
    let mut service = NetworkService::new(Local);
    check(service.install(1, b"tracker\n").is_ok())?;
    let top = service.commit(1, Origin::Journal, Mode::Regular, 0);
    let sibling = service.commit(2, Origin::Journal, Mode::Private, 1);
    let mut page = Worker::launch(1, &top, 1, Origin::Journal)?;
    let mut iframe = Worker::launch(1, &top, 2, Origin::Studio)?;
    let mut private = Worker::launch(2, &sibling, 3, Origin::Journal)?;
    check(page.pid != iframe.pid && private.pid != page.pid && private.pid != iframe.pid)?;
    let mut silent =
        usize::from(page.silent) + usize::from(iframe.silent) + usize::from(private.silent);
    for bad in [
        &b"\x01S\x01MTX"[..],
        b"\x02J\x01MTX",
        b"\x02S\x02MTX",
        b"\x02S\x01MT",
        b"\x02S\x01MTXX",
        b"\x02S\x01MTA",
    ] {
        check(!iframe.matches(bad))?;
    }
    let mut composite = page.paint(&mut service, false)?;
    let embedded = iframe.paint(&mut service, false)?;
    for y in 0..4 {
        composite[8 * y + 4..8 * y + 8].copy_from_slice(&embedded[8 * y..8 * y + 4]);
    }
    check(&composite[..8] == b"JJJJSSSS" && &composite[8..16] == b"JMMMSMMM")?;

    check(service.pause(1, &top, true))?;
    iframe.paint(&mut service, true)?;
    private.paint(&mut service, false)?;
    let pending = iframe.request()?;
    iframe.finish(true)?;
    check(service.pause(1, &top, false))?;
    let mut restored = Worker::launch(1, &top, 4, Origin::Studio)?;
    silent += usize::from(restored.silent);
    check(!restored.matches(&pending) && !restored.matches(b"\x02S\x01MTX"))?;
    restored.paint(&mut service, false)?;

    let next = service.commit(1, Origin::Studio, Mode::Regular, 0);
    page.stale(&mut service)?;
    restored.stale(&mut service)?;
    private.paint(&mut service, false)?;
    check(service.close(2, &sibling))?;
    private.stale(&mut service)?;
    let mut current = Worker::launch(1, &next, 5, Origin::Studio)?;
    silent += usize::from(current.silent);
    current.paint(&mut service, false)?;
    current.finish(false)?;
    check(service.close(1, &next))?;
    println!("renderers=5 appcontainers=5 capabilities=0 file_denied=5 tcp_denied={} tcp_no_contact_1s={silent} controls=10 iframe=ok stale=3 restored=1 retired=5", 5 - silent);
    Ok(())
}
