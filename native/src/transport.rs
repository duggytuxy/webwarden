//! Single-use connections for a closed HTTPS fixture. Never resolve a supplied URL.
use crate::check;
use rustls::client::Resumption;
use rustls::pki_types::{CertificateDer, ServerName};
use rustls::{ClientConfig, ClientConnection, RootCertStore, StreamOwned};
use socket2::{Domain, Protocol, SockRef, Socket, Type};
use std::io::{self, Error, ErrorKind, Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpStream};
use std::sync::mpsc::{sync_channel, SyncSender};
use std::sync::Arc;
use std::time::{Duration, Instant};
use wardencore::network::{LiveTransport, Permit, Response, Transport};
use wardencore::Destination;

#[path = "desktop_tls.rs"]
pub mod desktop_tls;

const LIMIT: Duration = Duration::from_secs(2);
const CONNECT_LIMIT: Duration = Duration::from_millis(100);
const PROBE_INTERVAL: Duration = Duration::from_millis(2);
const MAX_HEADER: usize = 256;
const SUCCESS: &[u8] = b"HTTP/1.1 204 No Content\r\nConnection: close\r\n\r\n";
pub const ROUTES: [Destination; 4] = [
    Destination::Media,
    Destination::Tracker,
    Destination::Beacon,
    Destination::Manual,
];

fn hostname(destination: Destination) -> &'static str {
    match destination {
        Destination::Media => "media.test",
        Destination::Tracker => "tracker.test",
        Destination::Beacon => "beacon.test",
        Destination::Manual => "manual.test",
    }
}

// These are the only wire formats accepted by this experiment. No generic
// URI parsing, implicit port, proxy, cookies, alternate schemes or retries.
fn parse(data: &[u8], port: u16, path: &str) -> io::Result<Response> {
    if data == SUCCESS {
        return Ok(Response::Delivered);
    }
    for target in ROUTES {
        let host = hostname(target);
        let allowed = format!(
            "HTTP/1.1 302 Found\r\nLocation: https://{host}:{port}{path}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
        );
        if data == allowed.as_bytes() {
            return Ok(Response::Redirect(target));
        }
    }
    Err(Error::new(
        ErrorKind::InvalidData,
        "Unknown fixture response",
    ))
}

fn remaining(deadline: Instant) -> io::Result<Duration> {
    deadline
        .checked_duration_since(Instant::now())
        .filter(|value| !value.is_zero())
        .ok_or_else(|| ErrorKind::TimedOut.into())
}

// Private IPv4 loopback only. The same socket is registered before the single connect
// attempt. A full listen queue must not hold up cancellation until the timeout.
fn live_connect(address: SocketAddr, deadline: Instant, permit: &Permit) -> io::Result<TcpStream> {
    permit.check()?;
    let until = deadline.min(Instant::now() + CONNECT_LIMIT);
    let socket = Socket::new(Domain::IPV4, Type::STREAM, Some(Protocol::TCP))?;
    socket.set_nonblocking(true)?;
    let stream = TcpStream::from(socket);
    permit.attach(&stream)?;
    let target = address.into();
    let socket = SockRef::from(&stream);
    let attempt = {
        let _admission = permit.begin_io()?;
        remaining(until)?;
        socket.connect(&target)
    };
    if let Err(error) = attempt {
        #[cfg(unix)]
        let pending = error.raw_os_error() == Some(libc::EINPROGRESS);
        #[cfg(windows)]
        let pending = error.kind() == ErrorKind::WouldBlock;
        if !pending {
            return Err(error);
        }
    }
    loop {
        permit.check()?;
        remaining(until)?;
        if let Some(error) = stream.take_error()? {
            return Err(error);
        }
        // An empty SO_ERROR alone cannot distinguish pending from connected.
        match stream.peer_addr() {
            Ok(peer) if peer == address => break,
            Ok(_) => return Err(ErrorKind::InvalidData.into()),
            Err(error) if error.kind() == ErrorKind::NotConnected => {
                permit.wait_for_io(PROBE_INTERVAL.min(remaining(until)?))?;
            }
            Err(error) => return Err(error),
        }
    }
    // Unix can request a nonblocking send per call. Winsock uses the
    // socket-wide setting, which must stay enabled for every live send.
    #[cfg(unix)]
    stream.set_nonblocking(false)?;
    permit.check()?;
    Ok(stream)
}

type WriteProbe = SyncSender<SyncSender<()>>;

// A TLS writer may retry a buffered record on flush. A dropped test
// controller must never disarm the barrier or permit that second write.
enum Barrier<'a> {
    Off,
    Armed(&'a WriteProbe),
    Failed,
}

impl Barrier<'_> {
    fn before_write(&mut self, budget: Duration) -> io::Result<()> {
        match *self {
            Self::Off => return Ok(()),
            Self::Failed => return Err(ErrorKind::ConnectionAborted.into()),
            Self::Armed(probe) => {
                *self = Self::Failed;
                let (resume, wait) = sync_channel(1);
                probe.try_send(resume).map_err(io::Error::other)?;
                wait.recv_timeout(budget).map_err(io::Error::other)?;
                *self = Self::Off;
            }
        }
        Ok(())
    }
}

struct TimedSocket<'a> {
    barrier: Barrier<'a>,
    permit: Option<&'a Permit>,
    stream: TcpStream,
    deadline: Instant,
}

impl TimedSocket<'_> {
    fn remaining(&self) -> io::Result<Duration> {
        if let Some(permit) = self.permit {
            permit.check()?;
        }
        remaining(self.deadline)
    }
}

impl Read for TimedSocket<'_> {
    fn read(&mut self, data: &mut [u8]) -> io::Result<usize> {
        #[cfg(windows)]
        if let Some(permit) = self.permit {
            loop {
                let budget = self.remaining()?;
                match self.stream.read(data) {
                    Err(e) if e.kind() == ErrorKind::WouldBlock => {
                        permit.wait_for_io(PROBE_INTERVAL.min(budget))?;
                    }
                    result => return result,
                }
            }
        }
        self.stream.set_read_timeout(Some(self.remaining()?))?;
        self.stream.read(data)
    }
}

impl Write for TimedSocket<'_> {
    fn write(&mut self, data: &[u8]) -> io::Result<usize> {
        let budget = self.remaining()?;
        self.barrier.before_write(budget)?;
        let Some(permit) = self.permit else {
            self.stream.set_write_timeout(Some(budget))?;
            return self.stream.write(data);
        };
        let socket = SockRef::from(&self.stream);
        loop {
            let sent = {
                // Serialize just one nonblocking send with revocation. Never hold
                // the guard during TLS work, readiness waits or a blocking write.
                let _admission = permit.begin_io()?;
                remaining(self.deadline)?;
                #[cfg(unix)]
                let result = socket.send_with_flags(data, libc::MSG_DONTWAIT | libc::MSG_NOSIGNAL);
                #[cfg(windows)]
                let result = socket.send(data);
                result
            };
            match sent {
                Err(error) if error.kind() == ErrorKind::WouldBlock => {
                    permit.wait_for_io(PROBE_INTERVAL.min(self.remaining()?))?;
                }
                result => return result,
            }
        }
    }

    fn flush(&mut self) -> io::Result<()> {
        self.stream.flush()
    }
}

#[derive(Clone)]
pub struct Https {
    probe: Option<WriteProbe>,
    config: Arc<ClientConfig>,
    port: u16,
    comparison: bool,
}

impl Https {
    pub fn new(port: u16, der: Vec<u8>, comparison: bool) -> io::Result<Self> {
        Self::with_config(port, Self::configuration(der)?, comparison)
    }

    fn configuration(der: Vec<u8>) -> io::Result<Arc<ClientConfig>> {
        if der.is_empty() || der.len() > 4096 {
            return Err(ErrorKind::InvalidInput.into());
        }
        let mut roots = RootCertStore::empty();
        roots
            .add(CertificateDer::from(der))
            .map_err(|_| ErrorKind::InvalidData)?;
        #[expect(
            deprecated,
            reason = "The loopback lab has no post-quantum interoperability goal"
        )]
        let provider = rustls::crypto::ring::default_provider();
        let mut config = ClientConfig::builder_with_provider(provider.into())
            .with_protocol_versions(&[&rustls::version::TLS13])
            .map_err(|_| ErrorKind::InvalidInput)?
            .with_root_certificates(roots)
            .with_no_client_auth();
        config.resumption = Resumption::disabled();
        Ok(Arc::new(config))
    }

    fn with_config(port: u16, config: Arc<ClientConfig>, comparison: bool) -> io::Result<Self> {
        if port < 1024 {
            return Err(ErrorKind::InvalidInput.into());
        }
        Ok(Self {
            probe: None,
            config,
            port,
            comparison,
        })
    }

    pub fn watch_prewrite(&mut self, probe: WriteProbe) {
        self.probe = Some(probe);
    }

    fn path(&self, sequence: u32) -> io::Result<String> {
        match (self.comparison, sequence) {
            (true, 1..=72) => {
                let index = sequence - 1;
                Ok(format!(
                    "/probe/core/{}/{}",
                    index / 12 + 1,
                    (index % 12) / 4
                ))
            }
            (false, 1..=528) => Ok(format!("/native/{sequence}")),
            _ => Err(ErrorKind::InvalidInput.into()),
        }
    }
}

impl Transport for Https {
    type Error = io::Error;

    fn exchange(&mut self, destination: Destination, sequence: u32) -> io::Result<Response> {
        self.exchange_inner(destination, sequence, None)
    }
}

impl LiveTransport for Https {
    fn exchange_live(
        &mut self,
        destination: Destination,
        sequence: u32,
        permit: &Permit,
    ) -> io::Result<Response> {
        self.exchange_inner(destination, sequence, Some(permit))
    }
}

impl Https {
    fn request<'a>(
        &'a self,
        socket: TimedSocket<'a>,
        destination: Destination,
        sequence: u32,
        path: &str,
    ) -> io::Result<StreamOwned<ClientConnection, TimedSocket<'a>>> {
        let permit = socket.permit;
        let host = hostname(destination);
        let name = ServerName::try_from(host).map_err(|_| ErrorKind::InvalidInput)?;
        let tls =
            ClientConnection::new(self.config.clone(), name).map_err(|_| ErrorKind::InvalidData)?;
        socket.stream.set_nodelay(true)?;
        let mut channel = StreamOwned::new(tls, socket);
        // Authenticate before releasing even the synthetic path.
        while channel.conn.is_handshaking() {
            if let Some(permit) = permit {
                permit.check()?;
            }
            channel.conn.complete_io(&mut channel.sock)?;
        }
        // A fresh certificate check must precede the HTTP request.
        check(channel.conn.protocol_version() == Some(rustls::ProtocolVersion::TLSv1_3))?;
        check(matches!(
            channel.conn.handshake_kind(),
            Some(rustls::HandshakeKind::Full | rustls::HandshakeKind::FullWithHelloRetryRequest)
        ))?;
        let request = format!(
            "GET {path} HTTP/1.1\r\nHost: {host}:{}\r\nConnection: close\r\n\r\n",
            self.port
        );
        if let Some(permit) = permit {
            permit.check()?;
        }
        if sequence == 2 && permit.is_some() {
            if let Some(probe) = self.probe.as_ref() {
                channel.sock.barrier = Barrier::Armed(probe);
            }
        }
        channel.write_all(request.as_bytes())?;
        channel.flush()?;
        Ok(channel)
    }

    fn exchange_inner(
        &self,
        destination: Destination,
        sequence: u32,
        permit: Option<&Permit>,
    ) -> io::Result<Response> {
        let path = self.path(sequence)?;
        let address = SocketAddr::from((Ipv4Addr::LOCALHOST, self.port));
        let deadline = Instant::now() + LIMIT;
        let stream = match permit {
            Some(active) => live_connect(address, deadline, active)?,
            None => {
                let stream = TcpStream::connect_timeout(&address, LIMIT)?;
                if stream.peer_addr()? != address {
                    return Err(ErrorKind::InvalidData.into());
                }
                stream
            }
        };
        let mut channel = self.request(
            TimedSocket {
                barrier: Barrier::Off,
                stream,
                deadline,
                permit,
            },
            destination,
            sequence,
            &path,
        )?;
        let mut header = [0; MAX_HEADER];
        let mut used = 0;
        while used < header.len() {
            let count = channel.read(&mut header[used..])?;
            channel.sock.remaining()?;
            if count == 0 {
                return Err(ErrorKind::UnexpectedEof.into());
            }
            used += count;
            if header[..used].windows(4).any(|bytes| bytes == b"\r\n\r\n") {
                return parse(&header[..used], self.port, &path);
            }
        }
        Err(ErrorKind::InvalidData.into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prewrite_failure_stays_closed_on_flush() {
        let (notify, paused) = sync_channel(1);
        let mut barrier = Barrier::Armed(&notify);
        std::thread::scope(|scope| {
            scope.spawn(move || drop(paused.recv_timeout(LIMIT).unwrap()));
            assert!(barrier.before_write(LIMIT).is_err());
        });
        assert_eq!(
            barrier.before_write(LIMIT).unwrap_err().kind(),
            ErrorKind::ConnectionAborted
        );

        let (notify, _paused) = sync_channel(1);
        let mut barrier = Barrier::Armed(&notify);
        assert!(barrier.before_write(Duration::ZERO).is_err());
        assert_eq!(
            barrier.before_write(LIMIT).unwrap_err().kind(),
            ErrorKind::ConnectionAborted
        );
    }

    #[test]
    fn accept_only_a_closed_redirect_with_the_current_path_and_port() {
        for (url, accepted) in [
            ("https://tracker.test:41000/native/3", true),
            ("https://tracker.test:41000/native/4", false),
            ("https://tracker.test:41001/native/3", false),
            ("http://tracker.test:41000/native/3", false),
            ("https://other.test:41000/native/3", false),
            ("https://tracker.test:41000/native/3?extra", false),
            ("https://user@tracker.test:41000/native/3", false),
        ] {
            let response = format!("HTTP/1.1 302 Found\r\nLocation: {url}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
            assert_eq!(
                parse(response.as_bytes(), 41000, "/native/3").is_ok(),
                accepted
            );
        }
    }

    #[test]
    fn malformed_success_is_not_delivery() {
        assert_eq!(
            parse(SUCCESS, 41000, "/native/3").unwrap(),
            Response::Delivered
        );
        for data in [&SUCCESS[..12], b"HTTP/1.1 200 OK\r\n\r\n", b""] {
            assert!(parse(data, 41000, "/native/3").is_err());
        }
        assert!(parse(&[SUCCESS, b"extra"].concat(), 41000, "/native/3").is_err());
    }
}
