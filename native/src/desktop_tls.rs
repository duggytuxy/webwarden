//! The only desktop peer is a test receiver on the other end of a checked
//! loopback pair. Drop its listener before sending even the ClientHello.
use super::{remaining, Barrier, Https, TimedSocket, LIMIT};
use crate::check;
use rustls::pki_types::{CertificateDer, PrivateKeyDer};
use rustls::{ServerConfig, ServerConnection, StreamOwned};
use std::io::{self, ErrorKind, Read, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::sync::Arc;
use std::time::Instant;
use wardencore::Destination;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Accepted {
    Media([u8; 5]),
    Tracker,
    Beacon,
}

const OK: &[u8] = b"HTTP/1.1 200 OK\r\nContent-Length: 5\r\nConnection: close\r\n\r\n";
const EMPTY: &[u8] = b"HTTP/1.1 204 No Content\r\nConnection: close\r\n\r\n";

pub struct Endpoint {
    server: Arc<ServerConfig>,
    client: Arc<rustls::ClientConfig>,
}

impl Endpoint {
    pub fn new(root: Vec<u8>, certificate: Vec<u8>, key: Vec<u8>) -> io::Result<Self> {
        let private = PrivateKeyDer::try_from(key).map_err(|_| ErrorKind::InvalidData)?;
        #[expect(
            deprecated,
            reason = "Match the existing isolated TLS 1.3 client provider"
        )]
        let provider = rustls::crypto::ring::default_provider();
        let mut server = ServerConfig::builder_with_provider(provider.into())
            .with_protocol_versions(&[&rustls::version::TLS13])
            .map_err(|_| ErrorKind::InvalidData)?
            .with_no_client_auth()
            .with_single_cert(vec![CertificateDer::from(certificate)], private)
            .map_err(|_| ErrorKind::InvalidData)?;
        server.send_tls13_tickets = 0;
        Ok(Self {
            server: Arc::new(server),
            client: Https::configuration(root)?,
        })
    }

    pub fn exchange(&self, target: Destination, seq: u32) -> io::Result<Accepted> {
        check(seq > 0 && target != Destination::Manual)?;
        let deadline = Instant::now() + LIMIT;
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
        let addr = listener.local_addr()?;
        // Share only immutable configuration within this launch. No socket,
        // session ticket, certificate decision or grant survives an exchange.
        let client = Https::with_config(addr.port(), Arc::clone(&self.client), false)?;
        let stream = TcpStream::connect_timeout(&addr, remaining(deadline)?)?;
        check(stream.peer_addr()? == addr && stream.local_addr()?.ip() == Ipv4Addr::LOCALHOST)?;
        listener.set_nonblocking(true)?;
        let (receiver, peer) = loop {
            match listener.accept() {
                Ok(pair) => break pair,
                Err(error)
                    if matches!(error.kind(), ErrorKind::WouldBlock | ErrorKind::Interrupted) =>
                {
                    std::thread::sleep(
                        remaining(deadline)?.min(std::time::Duration::from_millis(1)),
                    );
                }
                Err(error) => return Err(error),
            }
        };
        drop(listener);
        check(peer == stream.local_addr()? && receiver.local_addr()? == addr)?;
        receiver.set_nonblocking(false)?;
        receiver.set_nodelay(true)?;
        let socket = |stream| TimedSocket {
            barrier: Barrier::Off,
            stream,
            deadline,
            permit: None,
        };
        let server =
            ServerConnection::new(self.server.clone()).map_err(|_| ErrorKind::InvalidData)?;
        std::thread::scope(|scope| {
            let worker = std::thread::Builder::new().spawn_scoped(scope, move || {
                receive(StreamOwned::new(server, socket(receiver)), seq, addr.port())
            })?;
            let result = (|| {
                let mut stream =
                    client.request(socket(stream), target, seq, &format!("/desktop/{seq}"))?;
                read_response(&mut stream, target)
            })();
            let observed = worker.join().map_err(|_| ErrorKind::Other)?;
            let delivered = result?;
            check(observed? == target)?;
            remaining(deadline)?;
            Ok(delivered)
        })
    }
}

// Read exactly the fixed body and require authenticated closure. No redirects,
// truncated replies, extra bytes or attacker-controlled allocations.
fn read_response(mut input: impl Read, target: Destination) -> io::Result<Accepted> {
    let expected = if target == Destination::Media {
        OK
    } else {
        EMPTY
    };
    let mut header = [0; OK.len()];
    input.read_exact(&mut header[..expected.len()])?;
    check(&header[..expected.len()] == expected)?;
    let result = match target {
        Destination::Media => {
            let mut catalog = [0; 5];
            input.read_exact(&mut catalog)?;
            check(&catalog == wardencore::raster::MEDIA)?;
            Accepted::Media(catalog)
        }
        Destination::Tracker => Accepted::Tracker,
        Destination::Beacon => Accepted::Beacon,
        Destination::Manual => return Err(ErrorKind::PermissionDenied.into()),
    };
    check(input.read(&mut [0])? == 0)?;
    Ok(result)
}

fn receive(
    mut tls: StreamOwned<ServerConnection, TimedSocket<'_>>,
    seq: u32,
    port: u16,
) -> io::Result<Destination> {
    let mut bytes = [0; 160];
    let mut n = 0;
    while n < bytes.len() {
        let count = tls.read(&mut bytes[n..])?;
        check(count != 0)?;
        n += count;
        if bytes[..n].ends_with(b"\r\n\r\n") {
            break;
        }
    }
    check(tls.conn.protocol_version() == Some(rustls::ProtocolVersion::TLSv1_3))?;
    let host = tls.conn.server_name().ok_or(ErrorKind::InvalidData)?;
    let target = match host {
        "media.test" => Destination::Media,
        "tracker.test" => Destination::Tracker,
        "beacon.test" => Destination::Beacon,
        _ => return Err(ErrorKind::PermissionDenied.into()),
    };
    check(
        bytes[..n]
            == *format!(
                "GET /desktop/{seq} HTTP/1.1\r\nHost: {host}:{port}\r\nConnection: close\r\n\r\n"
            )
            .as_bytes(),
    )?;
    // Buffer the fixed message before flushing it and close_notify together.
    let mut writer = tls.conn.writer();
    if target == Destination::Media {
        writer.write_all(OK)?;
        writer.write_all(wardencore::raster::MEDIA)?;
    } else {
        writer.write_all(EMPTY)?;
    }
    tls.conn.send_close_notify();
    tls.flush()?;
    Ok(target)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_a_complete_catalog_can_be_rendered() {
        let body = [OK, b"JCASN"].concat();
        for n in 0..body.len() {
            assert!(read_response(&body[..n], Destination::Media).is_err());
        }
        for bad in [b"JCASX".as_slice(), b"JCASN!", b"JCSAN", b""] {
            assert!(read_response([OK, bad].concat().as_slice(), Destination::Media).is_err());
        }
        assert!(read_response(&body[..], Destination::Tracker).is_err());
        assert!(read_response(EMPTY, Destination::Media).is_err());
        assert!(read_response(EMPTY, Destination::Manual).is_err());
        assert_eq!(
            read_response(&body[..], Destination::Media).unwrap(),
            Accepted::Media(*b"JCASN")
        );
    }
}
