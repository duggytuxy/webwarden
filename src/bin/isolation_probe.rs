//! A fixed diagnostic for tools/isolation.py. This never runs browser content.
#![forbid(unsafe_code)]

use std::io::{self, Error, ErrorKind, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::path::Path;
use std::time::Duration;
use std::{env, fs, process};

fn main() -> io::Result<()> {
    if process::id() != 1
        || env::current_dir()? != Path::new("/")
        || env::vars_os().any(|(key, value)| key != "PWD" || value != "/")
    {
        return Err(Error::other("Unexpected process environment"));
    }

    let mut args = env::args().skip(1);
    let name = args.next().ok_or(Error::other("Missing directory name"))?;
    let port = args
        .next()
        .and_then(|value| value.parse::<u16>().ok())
        .filter(|port| *port != 0)
        .ok_or(Error::other("Invalid port"))?;
    if args.next().is_some()
        || !name.starts_with("webwarden-")
        || !name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
    {
        return Err(Error::other("Invalid probe arguments"));
    }

    // Recreate the same path in private scratch space as a positive control.
    let directory = Path::new("/tmp").join(name);
    let marker = directory.join("marker");
    if fs::File::open(&marker).err().map(|e| e.kind()) != Some(ErrorKind::NotFound) {
        return Err(Error::other("Expected an absent host marker"));
    }
    fs::create_dir(directory)?;
    fs::File::create_new(&marker)?.write_all(b"child")?;
    if fs::read(marker)? != b"child" {
        return Err(Error::other("Scratch file check failed"));
    }

    let address = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
    let attempt = TcpStream::connect_timeout(&address, Duration::from_secs(1));
    if attempt.err().map(|e| e.kind()) != Some(ErrorKind::ConnectionRefused) {
        return Err(Error::other("Expected a refused host connection"));
    }
    // Binding the identical endpoint would fail in the host network namespace.
    let _local = TcpListener::bind(address)?;
    println!("pid=1 marker=hidden scratch=ok host-loopback=refused local-bind=ok");
    Ok(())
}
