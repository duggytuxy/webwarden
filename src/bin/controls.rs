//! One session per trusted local page. No sockets or filesystem access.
#![forbid(unsafe_code)]
use std::convert::Infallible;
use std::io::{self, BufRead, ErrorKind, Read, Write};
use std::process::ExitCode;
use wardencore::controls::{Panel, MAX_COMMAND};
use wardencore::network::{Response, Transport};
use wardencore::snapshot::write_snapshot;
use wardencore::Destination;

struct Offline;
impl Transport for Offline {
    type Error = Infallible;
    fn exchange(&mut self, _: Destination, _: u32) -> Result<Response, Self::Error> {
        Ok(Response::Delivered)
    }
}

fn run(mut input: impl BufRead, mut out: impl Write) -> io::Result<()> {
    let mut panel = Panel::new(Offline)?;
    let mut frame = String::with_capacity(MAX_COMMAND + 1);
    loop {
        frame.clear();
        if input
            .by_ref()
            .take((MAX_COMMAND + 1) as u64)
            .read_line(&mut frame)?
            == 0
        {
            return Ok(());
        }
        let line = frame.strip_suffix('\n').ok_or(ErrorKind::InvalidData)?;
        write_snapshot(&mut out, &panel.command(line)?)?;
        out.write_all(b"\n")?;
        out.flush()?;
    }
}

fn main() -> ExitCode {
    if run(io::stdin().lock(), io::stdout().lock()).is_err() {
        eprintln!("Control session closed");
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn wire_risk_is_a_closed_vocabulary_and_clears_on_recovery() {
        let mut out = Vec::new();
        run(
            &b"0 init\n1 navigate 5\n2 navigate 6\n3 navigate 7\n4 navigate 4\n"[..],
            &mut out,
        )
        .unwrap();
        let text = std::str::from_utf8(&out).unwrap();
        let mut lines = text.lines();
        for code in ["none", "suspicious", "malicious", "disclosure", "none"] {
            let line = lines.next().unwrap();
            assert!(line.contains(&format!(r#""risk":"{code}""#)));
            assert_eq!(line.matches(r#""risk":"#).count(), 1);
        }
        assert!(lines.next().is_none());
    }

    #[test]
    fn framing_and_replay() {
        for invalid in [
            b"0 init".as_slice(),
            b"0 init\r\n",
            b"1 init\n",
            b"0 init  \n",
            b"0 init\0\n",
            b"\xff\n",
            &[b'a'; MAX_COMMAND + 2],
        ] {
            let mut out = Vec::new();
            assert!(run(invalid, &mut out).is_err());
            assert!(out.is_empty());
        }
        let mut out = Vec::new();
        assert!(run(
            &b"0 init\n1 select 2\n1 set site pause\n2 select 1\n"[..],
            &mut out
        )
        .is_err());
        assert_eq!(out.iter().filter(|&&b| b == b'\n').count(), 2);
    }
}
