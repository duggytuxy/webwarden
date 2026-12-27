//! Single owner, one authoritative panel, one reply per committed command.
//! Only fixed local resources can cross this channel.
use crate::check;
use crate::transport::desktop_tls::{Accepted, Endpoint};
use std::cell::Cell;
use std::fs;
use std::io::{self, BufRead, ErrorKind, Read, Write};
use std::path::Path;
use std::rc::Rc;
use wardencore::controls::{Panel, View, MAX_COMMAND};
use wardencore::network::{Response, Transport};
use wardencore::{snapshot::write_snapshot, Destination, Level};

#[derive(Default, Clone, Copy)]
struct Receipts {
    seq: u32,
    count: u8,
    catalog: [u8; 5],
}

impl Receipts {
    fn append(&mut self, seq: u32, accepted: Accepted) -> io::Result<()> {
        match (self.count, accepted) {
            (0, Accepted::Media(catalog)) if seq > 0 => {
                self.seq = seq;
                self.catalog = catalog;
            }
            (1, Accepted::Tracker) | (2, Accepted::Beacon) if self.seq == seq => (),
            _ => return Err(ErrorKind::InvalidData.into()),
        }
        self.count += 1;
        Ok(())
    }

    fn media(self, view: &View) -> io::Result<u8> {
        if view.tile.is_none() {
            check(self.count == 0 && (view.site == -1 || view.risk.is_some()))?;
            return Ok(b'-');
        }
        check(
            self.seq == view.seq
                && view.risk.is_none()
                && self.count
                    == if view.settings.level == Level::Pause {
                        3
                    } else {
                        1
                    },
        )?;
        let index = usize::try_from(view.site).map_err(|_| ErrorKind::InvalidData)?;
        self.catalog
            .get(index)
            .copied()
            .ok_or(ErrorKind::InvalidData.into())
    }
}

struct Desktop {
    endpoint: Endpoint,
    observed: Rc<Cell<Receipts>>,
}

impl Transport for Desktop {
    type Error = io::Error;
    fn exchange(&mut self, destination: Destination, sequence: u32) -> io::Result<Response> {
        let mut receipt = self.observed.get();
        let accepted = self.endpoint.exchange(destination, sequence)?;
        receipt.append(sequence, accepted)?;
        self.observed.set(receipt);
        Ok(Response::Delivered)
    }
}

// Read only from the private launch directory, never paths from the pipe.
fn material(parent: &Path, name: &str) -> io::Result<Vec<u8>> {
    let path = parent.join(name);
    let meta = fs::symlink_metadata(&path)?;
    check(meta.is_file() && (1..=4096).contains(&meta.len()) && path.canonicalize()? == path)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        check(meta.permissions().mode() & 0o077 == 0)?;
    }
    let mut bytes = Vec::new();
    fs::File::open(path)?.take(4097).read_to_end(&mut bytes)?;
    check(bytes.len() as u64 == meta.len())?;
    Ok(bytes)
}

// The palette has 16 entries. Each byte above 0x1f carries the palette
// index and a length of 1..13, or a length of 14 plus one extension byte.
// Runs of 237 may continue. Neither byte can be the record terminator.
const FRAME_LIMIT: usize = 4096;
const MAX_RUN: usize = 237;

fn encode_pixels(frame: &mut Vec<u8>, mut pixels: &[u8]) -> io::Result<()> {
    check(pixels.len() == 35_000)?;
    while let Some(&color) = pixels.first() {
        check((b'A'..=b'P').contains(&color))?;
        let limit = pixels.len().min(MAX_RUN);
        let count = pixels[..limit]
            .iter()
            .position(|&pixel| pixel != color)
            .unwrap_or(limit);
        let extra = count >= 14;
        // Reserve one byte for LF. Reject an unrepresentable scene outright.
        check(frame.len() < FRAME_LIMIT - 1 - usize::from(extra))?;
        frame.push(0x20 + ((count.min(14) - 1) as u8) * 16 + (color - b'A'));
        if extra {
            frame.push(0x20 + (count - 14) as u8);
        }
        pixels = &pixels[count..];
    }
    Ok(())
}

pub fn run(exe: &Path) -> io::Result<()> {
    let dir = exe
        .parent()
        .ok_or(ErrorKind::InvalidInput)?
        .canonicalize()?;
    check(dir == std::env::current_dir()?.canonicalize()?)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        check(dir.metadata()?.permissions().mode() & 0o077 == 0)?;
    }
    let endpoint = Endpoint::new(
        material(&dir, "root.der")?,
        material(&dir, "leaf.der")?,
        material(&dir, "leaf.pk8")?,
    )?;
    let observed = Rc::new(Cell::new(Receipts::default()));
    let mut panel = Panel::new(Desktop {
        endpoint,
        observed: Rc::clone(&observed),
    })?;
    let mut input = io::stdin().lock();
    let mut output = io::stdout().lock();
    let mut line = String::with_capacity(MAX_COMMAND + 1);
    let mut frame = Vec::with_capacity(FRAME_LIMIT);
    loop {
        line.clear();
        if input
            .by_ref()
            .take((MAX_COMMAND + 1) as u64)
            .read_line(&mut line)?
            == 0
        {
            return Ok(());
        }
        let view = panel.command(line.strip_suffix('\n').ok_or(ErrorKind::InvalidInput)?)?;
        let receipt = observed.take();
        let media = receipt.media(&view)?;
        frame.clear();
        write!(frame, "WW3 {} {} ", receipt.count, char::from(media))?;
        write_snapshot(&mut frame, &view)?;
        frame.push(b'#');
        check(frame.len() <= 384)?;
        if let Some(tile) = view.tile {
            let pixels = wardencore::raster::landscape(&tile, media)?;
            frame.extend_from_slice(&tile);
            encode_pixels(&mut frame, &pixels)?;
        }
        frame.push(b'\n');
        output.write_all(&frame)?;
        output.flush()?;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn runs_are_bounded_and_never_introduce_line_breaks() {
        for run in 1..=MAX_RUN {
            let mut pixels = vec![b'P'; 35_000];
            pixels[..run].fill(b'A');
            let mut frame = Vec::new();
            encode_pixels(&mut frame, &pixels).unwrap();
            assert!(frame.iter().all(|&b| b >= 0x20));
            let (n, next) = if run < 14 {
                (1 + usize::from((frame[0] - 0x20) / 16), 1)
            } else {
                assert_eq!(frame[0], 0xf0);
                (14 + usize::from(frame[1] - 0x20), 2)
            };
            assert_eq!(n, run);
            assert_eq!(frame[next], 0xff);
        }
        let mut frame = Vec::new();
        assert!(encode_pixels(&mut frame, &[b'A'; 20]).is_err());
        assert!(encode_pixels(&mut frame, &[b'Q'; 35_000]).is_err());
        assert!(encode_pixels(&mut frame, &b"AB".repeat(17_500)).is_err());
        assert_eq!(frame.len(), FRAME_LIMIT - 1);
    }

    #[test]
    fn only_a_single_matching_receiver_sequence_is_accepted() {
        let mut r = Receipts::default();
        let media = Accepted::Media(*b"JCASN");
        assert!(r.append(0, media).is_err());
        assert!(r.append(1, Accepted::Tracker).is_err());
        r.append(529, media).unwrap();
        assert!(r.append(529, media).is_err());
        assert!(r.append(529, Accepted::Beacon).is_err());
        assert!(r.append(528, Accepted::Tracker).is_err());
        r.append(529, Accepted::Tracker).unwrap();
        r.append(529, Accepted::Beacon).unwrap();
        assert_eq!(r.count, 3);
        assert!(r.append(529, Accepted::Beacon).is_err());
        assert!(r.append(530, media).is_err());
    }
}
