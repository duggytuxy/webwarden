//! Fixed raster worker. Each process paints one synthetic site, with no parser.
#![forbid(unsafe_code)]

use std::io::{self, Read, Write};
#[cfg(unix)]
use std::net::{Ipv4Addr, TcpListener};
#[cfg(unix)]
use std::path::Path;
use std::process;
#[cfg(any(unix, windows))]
use std::{env, fs};

use wardencore::raster::paint;

fn serve(mut input: impl Read, mut output: impl Write) -> io::Result<i32> {
    let mut owner = [0; 2];
    input.read_exact(&mut owner)?;
    let [generation, site] = owner;
    if generation == 0 || !matches!(site, b'J' | b'S') {
        return Err(io::Error::other("Invalid scene"));
    }
    for serial in 1..=17 {
        let mut command = [0];
        input.read_exact(&mut command)?;
        match command[0] {
            0 => return Ok(0),
            // Deliberate exit between frames to exercise channel retirement.
            255 => return Ok(42),
            value if value == serial && serial <= 16 => (),
            _ => return Err(io::Error::other("Invalid paint command")),
        }
        // Request the media, tracker and manually blocked slots in that order.
        output.write_all(&[generation, site, serial, b'M', b'T', b'X'])?;
        output.flush()?;
        let mut grants = [0];
        input.read_exact(&mut grants)?;
        // The supervisor can exercise a worker exit before granting a pending tile.
        if grants[0] == 255 {
            return Ok(42);
        }
        output.write_all(&paint(site, grants[0])?)?;
        output.flush()?;
    }
    Err(io::Error::other("Frame limit exceeded"))
}

#[cfg(unix)]
fn run() -> io::Result<i32> {
    if process::id() != 1
        || env::args_os().count() != 1
        || env::current_dir()? != Path::new("/")
        || env::vars_os().any(|(key, value)| key != "PWD" || value != "/")
    {
        return Err(io::Error::other("Unexpected worker environment"));
    }
    // Concurrent workers must both reserve the very same path and port.
    let _frame = fs::File::create_new("/tmp/frame")?;
    let _listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 49151))?;
    serve(io::stdin().lock(), io::stdout().lock())
}

// Check only the environment layout of the fixed Windows lab. These strings
// never name a file to open and cannot grant permission or prove identity.
#[cfg(any(windows, test))]
fn profile_layout(package: &str, app: &str, temp: &str, tmp: &str) -> bool {
    let Some((drive, tail)) = app.split_once(":\\") else {
        return false;
    };
    if drive.len() != 1
        || !drive.as_bytes()[0].is_ascii_alphabetic()
        || tail.contains(['/', ':'])
        || tail
            .split('\\')
            .any(|part| part.is_empty() || part.ends_with(['.', ' ']))
    {
        return false;
    }
    let mut parts = tail.rsplit('\\');
    for expected in ["AC", package, "Packages"] {
        if !parts
            .next()
            .is_some_and(|part| part.eq_ignore_ascii_case(expected))
        {
            return false;
        }
    }
    if parts.any(|part| part.eq_ignore_ascii_case(package)) {
        return false;
    }
    [temp, tmp].iter().all(|path| {
        let path = path.strip_suffix('\\').unwrap_or(path);
        path.strip_prefix(app) == Some("\\Temp")
    })
}

// The Windows supervisor independently verifies the suspended process token,
// both canaries and channel retirement. No worker report alone proves isolation.
#[cfg(windows)]
fn run() -> io::Result<i32> {
    use std::net::{Ipv4Addr, SocketAddr, TcpStream};
    use std::path::{Component, Prefix};
    use std::time::{Duration, Instant};

    let exe = env::current_exe()?;
    let cwd = env::current_dir()?;
    let local = matches!(cwd.components().next(),
        Some(Component::Prefix(prefix)) if matches!(prefix.kind(), Prefix::Disk(_)));
    let package = cwd
        .file_name()
        .and_then(|v| v.to_str())
        .ok_or(io::ErrorKind::InvalidData)?;
    let staged = package
        .strip_prefix("WEBwarden.")
        .is_some_and(|id| id.len() == 32 && id.bytes().all(|c| c.is_ascii_hexdigit()));
    if env::args_os().count() != 1 || !local || !staged || exe != cwd.join("renderer.exe") {
        return Ok(10);
    }
    let (Ok(app), Ok(temp), Ok(tmp)) =
        (env::var("LOCALAPPDATA"), env::var("TEMP"), env::var("TMP"))
    else {
        return Ok(13);
    };
    if !profile_layout(package, &app, &temp, &tmp) {
        return Ok(14);
    }

    let mut input = io::stdin().lock();
    let mut output = io::stdout().lock();
    let mut port = [0; 2];
    input.read_exact(&mut port)?;
    let port = u16::from_le_bytes(port);
    if port < 49152
        || fs::File::open(cwd.join("marker"))
            .err()
            .and_then(|e| e.raw_os_error())
            != Some(5)
    {
        return Ok(11);
    }
    let endpoint = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
    let limit = Duration::from_secs(1);
    let start = Instant::now();
    let result = match TcpStream::connect_timeout(&endpoint, limit) {
        Err(err) if err.raw_os_error() == Some(10013) => b'D',
        // Silent filtering is reported separately from WSAEACCES. A hung
        // process, a refused connection and a successful connect all fail.
        Err(err) if err.kind() == io::ErrorKind::TimedOut && start.elapsed() >= limit => b'T',
        _ => return Ok(12),
    };
    output.write_all(&[result])?;
    output.flush()?;
    serve(input, output)
}

#[cfg(not(any(unix, windows)))]
fn run() -> io::Result<i32> {
    Err(io::Error::other("No renderer sandbox"))
}

fn main() {
    process::exit(run().unwrap_or(1));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_profile_must_match_the_fresh_package_and_both_temporary_directories() {
        let package = "WEBwarden.0123456789abcdef0123456789abcdef";
        let base = r"C:\User\AppData\Local\Packages";
        let app = format!(r"{base}\{}\AC", package.to_ascii_lowercase());
        let temp = format!(r"{app}\Temp");
        let matches = |root: &str| {
            let child = format!(r"{root}\Temp");
            profile_layout(package, root, &child, &child)
        };
        assert!(matches(&app));
        assert!(matches(&format!(r"{base}\{package}\AC")));
        assert!(matches(&format!(r"C:\User\PACKAGES\{package}\ac")));
        for bad in [
            format!(r"\\server\share\Packages\{package}\AC"),
            format!(r"\\?\{app}"),
            format!(r"C:Packages\{package}\AC"),
            format!(r"C:\..\Packages\{package}\AC"),
            format!(r"C:\.\Packages\{package}\AC"),
            format!(r"{app}\Packages\{package}\AC"),
            format!(r"{base}\{package}0\AC"),
            format!(r"{base}\{package}\AC\extra"),
            format!(r"{base}\{package}\AC:stream"),
            format!("{base}\\{package}\\A\u{421}"),
            format!(r"{base}\other\AC"),
        ] {
            assert!(!matches(&bad));
        }
        for wrong in ["", r"C:\Temp", &app, &format!(r"{temp}\..")] {
            assert!(!profile_layout(package, &app, wrong, &temp));
            assert!(!profile_layout(package, &app, &temp, wrong));
        }
    }

    #[test]
    fn bounded_scene_rejects_bad_sequences_and_grants() {
        for input in [
            &b"\x00J"[..],
            b"\x01Z",
            b"\x01J\x02",
            b"\x01S\x01",
            b"\x01J\x01\x07",
            b"\x01S\x01\x03\x01",
        ] {
            assert!(serve(input, io::sink()).is_err());
        }
        let mut long = vec![1, b'J'];
        for serial in 1..=16 {
            long.extend([serial, 1]);
        }
        long.push(0);
        assert_eq!(serve(long.as_slice(), io::sink()).unwrap(), 0);
        long.pop();
        long.extend([17, 1, 0]);
        assert!(serve(long.as_slice(), io::sink()).is_err());
    }

    #[test]
    fn deliberate_exit_after_a_request_draws_no_tile() {
        let mut output = Vec::new();
        assert_eq!(serve(&b"\x02S\x01\xff"[..], &mut output).unwrap(), 42);
        assert_eq!(output, b"\x02S\x01MTX");
    }

    #[test]
    fn only_a_pause_can_draw_the_tracker_slot() {
        for (grant, count) in [(1, 0), (3, 12)] {
            let input = [1, b'J', 1, grant, 0];
            let mut output = Vec::new();
            assert_eq!(serve(input.as_slice(), &mut output).unwrap(), 0);
            assert_eq!(&output[..6], b"\x01J\x01MTX");
            let pixels = &output[6..];
            assert_eq!(pixels.len(), 64);
            assert_eq!(pixels.iter().filter(|&&c| c == b'T').count(), count);
            assert!(!pixels.contains(&b'X'));
        }
    }
}
