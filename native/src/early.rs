//! Fixed controller for the two early cancellation windows on private loopback.
use crate::{check, Https, Service};
use std::io::{self, Read, Write};
use std::sync::mpsc::sync_channel;
use std::thread;
use std::time::{Duration, Instant};
use wardencore::network::{Dispatch, LiveError, Request};
use wardencore::{Destination, Mode, Origin, Verdict};

fn signal(input: &mut impl Read, expected: u8) -> io::Result<()> {
    let mut tag = [0];
    input.read_exact(&mut tag)?;
    check(tag == [expected])
}

fn acknowledge(marker: &[u8]) -> io::Result<()> {
    let mut output = io::stdout().lock();
    output.write_all(marker)?;
    output.flush()
}

fn finish(service: &mut Service, request: &Request) -> io::Result<Option<Dispatch>> {
    let deadline = Instant::now() + Duration::from_secs(3);
    loop {
        match service.poll(request) {
            Ok(Some(result)) => return Ok(Some(result)),
            Err(LiveError::Cancelled) => return Ok(None),
            Ok(None) if Instant::now() < deadline => thread::sleep(Duration::from_micros(100)),
            _ => return Err(io::Error::other("Early cancellation check failed")),
        }
    }
}

pub fn run(mut transport: Https, input: &mut impl Read) -> io::Result<()> {
    let (notify, paused) = sync_channel(1);
    transport.watch_prewrite(notify);
    let mut service = Service::new(transport);
    check(service.install(1, crate::EXTENDED).is_ok())?;
    let doc = service.commit(1, Origin::Journal, Mode::Regular, 0);
    let start = |service: &mut Service, sequence| {
        service
            .start(1, &doc, Destination::Media, sequence)
            .map_err(|_| io::Error::other("Expected live request"))
    };

    // Linux observes SYN_SENT. Windows holds the first TLS handshake instead.
    signal(input, b'S')?;
    let first = start(&mut service, 1)?;
    signal(input, b'1')?;
    check(matches!(service.poll(&first), Ok(None)))?;
    check(service.cancel(&first))?;
    check(finish(&mut service, &first)?.is_none())?;
    acknowledge(b"C")?;

    // Stop after TLS authentication at the first application write boundary.
    signal(input, b'T')?;
    let second = start(&mut service, 2)?;
    let resume = paused
        .recv_timeout(Duration::from_secs(2))
        .map_err(io::Error::other)?;
    acknowledge(b"W")?;
    signal(input, b'2')?;
    check(matches!(service.poll(&second), Ok(None)))?;
    check(service.cancel(&second))?;
    resume.try_send(()).map_err(io::Error::other)?;
    check(finish(&mut service, &second)?.is_none())?;
    acknowledge(b"D")?;

    signal(input, b'R')?;
    check(input.read(&mut [0])? == 0)?;
    let third = start(&mut service, 3)?;
    let result = finish(&mut service, &third)?.ok_or(io::ErrorKind::InvalidData)?;
    check(result.attempts == 1 && result.decision.verdict == Verdict::Allow)?;
    check(service.close(1, &doc))?;
    acknowledge(b"OK\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn early_signals_must_be_exact_and_ordered() {
        for invalid in [b"".as_slice(), b"T", b"1", b"\0"] {
            assert!(signal(&mut &invalid[..], b'S').is_err());
        }
        let mut sequence = &b"S1T2R"[..];
        for marker in b"S1T2R" {
            signal(&mut sequence, *marker).unwrap();
        }
        assert!(sequence.is_empty());
    }
}
