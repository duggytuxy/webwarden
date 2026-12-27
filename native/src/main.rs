//! Native lab service. The private controller supplies a port, a per-run
//! trust anchor and phase acknowledgements. All operations are fixed here.
#![forbid(unsafe_code)]

mod controls;
mod desktop;
mod early;
#[cfg(unix)]
mod scene;
mod transport;

use std::io::{self, ErrorKind, Read, Write};
use std::path::Path;
use std::process::ExitCode;
use transport::{Https, ROUTES};
use wardencore::network::{Dispatch, DispatchError, NetworkService};
use wardencore::{Destination, Document, Mode, Origin, UpdateError, Verdict};

type Service = NetworkService<Https>;
const EXTENDED: &[u8] = b"tracker\nbeacon\n";

fn check(condition: bool) -> io::Result<()> {
    condition
        .then_some(())
        .ok_or_else(|| ErrorKind::InvalidData.into())
}

fn setup(input: &mut impl Read, comparison: bool) -> io::Result<Https> {
    let mut frame = [0; 4];
    input.read_exact(&mut frame)?;
    let port = u16::from_be_bytes([frame[0], frame[1]]);
    let size = usize::from(u16::from_be_bytes([frame[2], frame[3]]));
    check((1..=4096).contains(&size))?;
    let mut der = vec![0; size];
    input.read_exact(&mut der)?;
    Https::new(port, der, comparison)
}

fn issue(
    service: &mut Service,
    tab: u64,
    doc: &Document,
    target: Destination,
    sequence: u32,
) -> io::Result<Dispatch> {
    service
        .dispatch(tab, doc, target, sequence)
        .map_err(|_| io::Error::other("Exchange failed"))
}

fn comparison(service: &mut Service, input: &mut impl Read) -> io::Result<()> {
    check(service.install(1, EXTENDED).is_ok())?;
    let open = |s: &mut Service| {
        [
            s.commit(1, Origin::Journal, Mode::Regular, 0),
            s.commit(2, Origin::Journal, Mode::Regular, 0),
            s.commit(3, Origin::Studio, Mode::Regular, 0),
        ]
    };
    let mut documents = open(service);
    let mut output = io::stdout().lock();
    let mut sequence = 0;
    for phase in 1..=6 {
        let mut next = [0];
        input.read_exact(&mut next)?;
        check(next == [phase])?;
        if phase % 2 == 0 {
            documents = open(service);
        } else {
            check(service.pause(1, &documents[0], phase == 3))?;
        }
        let mut results = Vec::with_capacity(12);
        for (index, doc) in documents.iter().enumerate() {
            for target in ROUTES {
                sequence += 1;
                let result = issue(service, index as u64 + 1, doc, target, sequence)?;
                check(
                    result.decision.revision == Some(1)
                        && result.attempts == u8::from(result.decision.allows()),
                )?;
                results.push(b'0' + result.attempts);
            }
        }
        output.write_all(&results)?;
        output.flush()?;
    }
    Ok(())
}

fn cycle(service: &mut Service) -> io::Result<()> {
    let docs = [
        service.commit(1, Origin::Journal, Mode::Regular, 0),
        service.commit(2, Origin::Journal, Mode::Regular, 0),
        service.commit(3, Origin::Studio, Mode::Regular, 1),
        service.commit(4, Origin::Studio, Mode::Private, 1),
    ];
    let mut output = io::BufWriter::new(io::stdout().lock());
    let mut sequence = 0;
    for epoch in 0..=32 {
        if epoch > 0 {
            if epoch % 4 == 0 {
                check(service.install(epoch, b"tracker\nbeac") == Err(UpdateError::InvalidRules))?;
            } else {
                let payload = if epoch % 2 == 0 {
                    b"tracker\n"
                } else {
                    EXTENDED
                };
                check(service.install(epoch, payload).is_ok())?;
            }
        }
        check(service.pause(2, &docs[1], epoch % 3 == 1))?;
        for (index, doc) in docs.iter().enumerate() {
            let tab = index as u64 + 1;
            for target in ROUTES {
                sequence += 1;
                let result = issue(service, tab, doc, target, sequence)?;
                let decision = result.decision;
                check(result.attempts == u8::from(decision.allows()))?;
                writeln!(
                    output,
                    "{epoch} {tab} {target:?} {} {:?} {}",
                    decision.revision.unwrap_or(0),
                    decision.verdict,
                    result.attempts
                )?;
            }
        }
    }
    output.flush()
}

fn boundaries(service: &mut Service) -> io::Result<()> {
    let old = service.commit(1, Origin::Studio, Mode::Private, 1);
    check(service.install(1, EXTENDED).is_ok())?;
    let doc = service.commit(1, Origin::Journal, Mode::Regular, 0);
    let media = Destination::Media;
    let stale = issue(service, 1, &old, media, 8)?;
    check(stale.attempts == 0 && stale.decision.verdict == Verdict::InvalidContext)?;
    let blocked = issue(service, 1, &doc, media, 1)?;
    check(blocked.attempts == 1 && blocked.decision.verdict == Verdict::BlockTracker)?;
    check(service.pause(1, &doc, true))?;
    let manual = issue(service, 1, &doc, media, 2)?;
    check(manual.attempts == 1 && manual.decision.verdict == Verdict::BlockManual)?;
    let allowed = issue(service, 1, &doc, media, 3)?;
    check(allowed.attempts == 2 && allowed.decision.verdict == Verdict::Paused)?;
    for seq in [4, 6] {
        check(matches!(service.dispatch(1, &doc, media, seq),
            Err(DispatchError::Transport(e)) if e.kind() == ErrorKind::InvalidData))?;
    }
    check(matches!(
        service.dispatch(1, &doc, media, 5),
        Err(DispatchError::RedirectLimit)
    ))?;
    check(issue(service, 1, &doc, media, 7)?.decision.verdict == Verdict::Allow)?;
    check(service.close(1, &doc))?;
    let closed = issue(service, 1, &doc, media, 9)?;
    check(closed.attempts == 0 && closed.decision.verdict == Verdict::InvalidContext)?;
    println!("redirects=checked closed=denied stale=denied recovery=ok");
    Ok(())
}

fn bad_certificate(service: &mut Service) -> io::Result<()> {
    let doc = service.commit(1, Origin::Journal, Mode::Regular, 0);
    check(service.install(1, EXTENDED).is_ok())?;
    let Err(DispatchError::Transport(error)) = service.dispatch(1, &doc, Destination::Media, 1)
    else {
        return Err(ErrorKind::InvalidData.into());
    };
    let tls = error
        .get_ref()
        .and_then(|source| source.downcast_ref::<rustls::Error>());
    let Some(rustls::Error::InvalidCertificate(reason)) = tls else {
        return Err(ErrorKind::InvalidData.into());
    };
    let label = certificate_label(reason)?;
    println!("certificate={label}");
    Ok(())
}

// No certificate subject, time, host or raw error crosses the controller pipe.
fn certificate_label(reason: &rustls::CertificateError) -> io::Result<&'static str> {
    use rustls::CertificateError::*;
    match reason {
        BadSignature => Ok("bad-signature"),
        UnknownIssuer => Ok("unknown-issuer"),
        NotValidForName | NotValidForNameContext { .. } => Ok("wrong-name"),
        Expired | ExpiredContext { .. } => Ok("expired"),
        NotValidYet | NotValidYetContext { .. } => Ok("future"),
        InvalidPurpose | InvalidPurposeContext { .. } => Ok("client-only"),
        _ => Err(ErrorKind::InvalidData.into()),
    }
}

#[cfg(unix)]
fn lab_path(path: &Path) -> bool {
    path == Path::new("/network")
}

// The read-only test volume can receive a different drive letter on each boot.
// This layout check avoids accidental launches. The VM provides isolation.
#[cfg(windows)]
fn lab_path(path: &Path) -> bool {
    let Some(name) = path.to_str() else {
        return false;
    };
    matches!(name.as_bytes().first(), Some(b'D'..=b'Z' | b'd'..=b'z'))
        && name.get(1..) == Some(r":\WWLAB\network.exe")
}

fn run() -> io::Result<()> {
    let executable = std::env::current_exe()?;
    if executable.file_name()
        == Some(std::ffi::OsStr::new(if cfg!(windows) {
            "WardenCore.exe"
        } else {
            "WardenCore"
        }))
    {
        check(std::env::args_os().count() == 1)?;
        return desktop::run(&executable);
    }
    check(lab_path(&executable))?;
    let mut args = std::env::args_os().skip(1);
    let mode = args.next().ok_or(ErrorKind::InvalidInput)?;
    check(args.next().is_none())?;
    execute(
        mode.to_str().ok_or(ErrorKind::InvalidInput)?,
        &mut io::stdin().lock(),
    )
}

fn execute(mode: &str, input: &mut impl Read) -> io::Result<()> {
    // Reject unsupported modes before waiting for a bootstrap frame.
    let mut service = || setup(input, mode == "--comparison").map(Service::new);
    match mode {
        "--controls" => controls::run(setup(input, false)?),
        "--early" => early::run(setup(input, false)?, input),
        "--comparison" => comparison(&mut service()?, input),
        "--cycle" => cycle(&mut service()?),
        #[cfg(unix)]
        "--render" => scene::run(&mut service()?, input),
        "--boundaries" => boundaries(&mut service()?),
        "--bad-certificate" => bad_certificate(&mut service()?),
        _ => Err(ErrorKind::InvalidInput.into()),
    }
}

fn main() -> ExitCode {
    if run().is_err() {
        eprintln!("Native network check failed");
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unsupported_modes_do_not_consume_bootstrap() {
        for mode in [
            "--other",
            "",
            #[cfg(windows)]
            "--render",
        ] {
            let mut input = b"data".as_slice();
            assert_eq!(
                execute(mode, &mut input).unwrap_err().kind(),
                ErrorKind::InvalidInput
            );
            assert_eq!(input, b"data");
        }
    }

    #[cfg(windows)]
    #[test]
    fn require_exact_lab_layout() {
        for name in [r"D:\WWLAB\network.exe", r"e:\WWLAB\network.exe"] {
            assert!(lab_path(Path::new(name)));
        }
        for name in [
            r"C:\WWLAB\network.exe",
            r"D:WWLAB\network.exe",
            r"\\server\WWLAB\network.exe",
            r"\\?\D:\WWLAB\network.exe",
            r"D:\WWLAB\other.exe",
            r"D:\WWLAB\..\WWLAB\network.exe",
        ] {
            assert!(!lab_path(Path::new(name)));
        }
    }

    #[test]
    fn unrelated_certificate_errors_do_not_pass_negative_controls() {
        assert!(certificate_label(&rustls::CertificateError::BadEncoding).is_err());
    }

    #[test]
    fn bootstrap_rejects_empty_oversized_truncated_and_untrusted_inputs() {
        for bytes in [
            &[][..],
            &[8, 0, 0, 0],
            &[8, 0, 16, 1],
            &[8, 0, 0, 5, 1],
            &[8, 0, 0, 1, 0],
        ] {
            let mut input = bytes;
            assert!(setup(&mut input, false).is_err());
        }
    }
}
