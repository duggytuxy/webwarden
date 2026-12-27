//! The service owns both the trusted renderer channels and their network jobs.
//! The fixture can signal lifecycle events but cannot grant a resource.
use crate::{check, Service, EXTENDED};
use std::io::{self, Read};
use std::thread;
use std::time::{Duration, Instant};
use wardencore::network::{Dispatch, LiveError, Request, StartError};
use wardencore::render::{Pending, Worker, SLOTS};
use wardencore::{Destination, Document, Mode, Origin, UpdateError, Verdict};

fn failure() -> io::Error {
    io::Error::other("Renderer dispatch failed")
}

// An exclusive borrow pins this exact IPC channel until the complete tile
// has been checked or retired. Dropping the job also revokes its socket.
struct Frame<'a> {
    pending: Pending<'a>,
    flight: Request,
    sequence: u32,
    disconnected: bool,
}

impl<'a> Frame<'a> {
    fn start(service: &mut Service, worker: &'a mut Worker, sequence: u32) -> io::Result<Self> {
        let pending = worker.request()?;
        let flight = service
            .start(pending.tab(), pending.document(), SLOTS[0], sequence)
            .map_err(|_| failure())?;
        Ok(Self {
            pending,
            flight,
            sequence,
            disconnected: false,
        })
    }

    fn wait(&mut self, service: &mut Service) -> io::Result<Option<Dispatch>> {
        let deadline = Instant::now() + Duration::from_secs(9);
        loop {
            if !self.disconnected && self.pending.check_live().is_err() {
                service.cancel(&self.flight);
                self.disconnected = true;
            }
            match service.poll(&self.flight) {
                Ok(Some(outcome)) if !self.disconnected => return Ok(Some(outcome)),
                Err(LiveError::Cancelled) => return Ok(None),
                Ok(None) if Instant::now() < deadline => thread::sleep(Duration::from_millis(1)),
                _ => return Err(failure()),
            }
        }
    }

    fn discard(self) -> io::Result<Option<[u8; 64]>> {
        if !self.disconnected {
            self.pending.deny()?;
        }
        Ok(None)
    }

    fn finish(self, service: &mut Service) -> io::Result<Option<[u8; 64]>> {
        self.finish_with(service, |_| Ok(()))
    }

    fn finish_with(
        mut self,
        service: &mut Service,
        mut on_tracker: impl FnMut(&mut Service) -> io::Result<()>,
    ) -> io::Result<Option<[u8; 64]>> {
        let Some(media) = self.wait(service)? else {
            return self.discard();
        };
        let mut results = [media; 3];
        for index in 1..SLOTS.len() {
            self.pending.check_live()?;
            let next = service.start(
                self.pending.tab(),
                self.pending.document(),
                SLOTS[index],
                self.sequence,
            );
            results[index] = match next {
                Err(StartError::Denied(result)) => result,
                Ok(job) => {
                    self.flight = job;
                    if SLOTS[index] == Destination::Tracker {
                        on_tracker(service)?;
                    }
                    let Some(result) = self.wait(service)? else {
                        return self.discard();
                    };
                    result
                }
                _ => return Err(failure()),
            };
        }
        // No lifecycle change may intervene between the final poll and grant.
        self.pending.paint(results).map(Some)
    }
}

fn paint(
    service: &mut Service,
    worker: &mut Worker,
    seq: u32,
    paused: bool,
) -> io::Result<[u8; 64]> {
    let tile = Frame::start(service, worker, seq)?
        .finish(service)?
        .ok_or_else(failure)?;
    check(tile.contains(&b'T') == paused)?;
    Ok(tile)
}

fn signal(input: &mut impl Read, expected: u8) -> io::Result<()> {
    let mut tag = [0];
    input.read_exact(&mut tag)?;
    check(tag == [expected])
}

fn stale(service: &mut Service, doc: &Document) -> io::Result<()> {
    check(matches!(service.start(1, doc, Destination::Media, 18),
        Err(StartError::Denied(result)) if result.decision.verdict == Verdict::InvalidContext
            && result.attempts == 0))
}

pub fn run(service: &mut Service, input: &mut impl Read) -> io::Result<()> {
    check(service.install(1, EXTENDED).is_ok())?;
    let top = service.commit(1, Origin::Journal, Mode::Regular, 0);
    let sibling = service.commit(2, Origin::Journal, Mode::Private, 1);
    let mut page = Worker::launch(1, &top, 1, Origin::Journal)?;
    let mut embedded = Worker::launch(1, &top, 2, Origin::Studio)?;
    let mut other = Worker::launch(2, &sibling, 3, Origin::Journal)?;
    let mut composite = paint(service, &mut page, 1, false)?;
    let frame = paint(service, &mut embedded, 2, false)?;
    for (row, source) in composite
        .chunks_exact_mut(8)
        .zip(frame.chunks_exact(8))
        .take(4)
    {
        row[4..].copy_from_slice(&source[..4]);
    }
    check(&composite[..16] == b"JJJJSSSSJMMMSMMM")?;
    check(service.pause(1, &top, true))?;
    paint(service, &mut page, 3, true)?;
    paint(service, &mut other, 4, false)?;
    check(service.pause(1, &top, false))?;

    // The test peer withholds replies until the controller changes document.
    // Two jobs share the retired document. The private sibling must finish.
    let first = Frame::start(service, &mut page, 5)?;
    signal(input, 5)?;
    let second = Frame::start(service, &mut embedded, 6)?;
    signal(input, 6)?;
    let third = Frame::start(service, &mut other, 7)?;
    signal(input, 7)?;
    let next = service.commit(1, Origin::Studio, Mode::Regular, 0);
    check(first.finish(service)?.is_none() && second.finish(service)?.is_none())?;
    check(third.finish(service)?.is_some())?;
    stale(service, &top)?;

    let mut navigated = Worker::launch(1, &next, 4, Origin::Studio)?;
    let handshake = Frame::start(service, &mut navigated, 8)?;
    signal(input, 8)?;
    check(service.close(1, &next))?;
    check(handshake.finish(service)?.is_none())?;
    let current = service.commit(1, Origin::Journal, Mode::Regular, 0);
    stale(service, &next)?;

    let mut failed = Worker::launch(1, &current, 5, Origin::Journal)?;
    let mut interrupted = Frame::start(service, &mut failed, 9)?;
    signal(input, 9)?;
    interrupted.pending.crash()?;
    check(interrupted.finish(service)?.is_none())?;

    let mut restored = Worker::launch(1, &current, 6, Origin::Journal)?;
    paint(service, &mut restored, 10, false)?;
    let valid = Frame::start(service, &mut restored, 11)?;
    signal(input, 11)?;
    check(service.install(2, b"tracker\nbeac") == Err(UpdateError::InvalidRules))?;
    check(valid.finish(service)?.is_some())?;
    let partial = Frame::start(service, &mut restored, 12)?;
    signal(input, 12)?;
    check(service.install(2, b"tracker\n").is_ok())?;
    check(partial.finish(service)?.is_none())?;
    paint(service, &mut other, 13, false)?;

    let mut active = Worker::launch(1, &current, 7, Origin::Journal)?;
    let stopped = Frame::start(service, &mut active, 14)?;
    signal(input, 14)?;
    check(service.cancel(&stopped.flight))?;
    check(stopped.finish(service)?.is_none())?;
    paint(service, &mut other, 15, false)?;

    // The media slot succeeded. Revoking the pause must discard it together
    // with the in-flight tracker, without handing either grant to the renderer.
    check(service.pause(1, &current, true))?;
    let mut paused = Worker::launch(1, &current, 8, Origin::Journal)?;
    let mixed = Frame::start(service, &mut paused, 16)?;
    let result = mixed.finish_with(service, |service| {
        signal(input, 16)?;
        check(service.pause(1, &current, false))
    })?;
    check(result.is_none())?;

    let mut last = Worker::launch(1, &current, 9, Origin::Journal)?;
    paint(service, &mut last, 17, false)?;
    last.finish(false)?;
    other.finish(false)?;
    check(service.close(1, &current) && service.close(2, &sibling))?;
    println!("rendered=10 cancelled=7 stale=2 recovery=ok");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_a_complete_matching_control_byte_advances_the_fixture() {
        for tag in [b"".as_slice(), &[0], &[6], &[255]] {
            assert!(signal(&mut &tag[..], 5).is_err());
        }
        let mut input = [5, 6].as_slice();
        signal(&mut input, 5).unwrap();
        signal(&mut input, 6).unwrap();
    }
}
