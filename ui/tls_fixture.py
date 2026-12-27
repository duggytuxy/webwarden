"""Verify eight synthetic Linux TLS peers without a listener or a trust-store change."""

from datetime import datetime, timezone
from hashlib import sha256
import json
import socket
import ssl
import subprocess
import sys
from tempfile import TemporaryFile
from time import monotonic


HOSTS = ("journal.example", "mail.example", "agenda.example", "studio.example",
         "notes.example", "review.example", "malware.example", "transfer.example")
ISSUER = "WEBwarden Lab CA"


def _path(file):
    return f"/proc/self/fd/{file.fileno()}"


def _issue(name, cert, key, deadline, authority=()):
    if not authority and name == ISSUER:
        options = ["-addext", "basicConstraints=critical,CA:TRUE,pathlen:0",
                   "-addext", "keyUsage=critical,keyCertSign,cRLSign"]
    elif authority and name in HOSTS:
        ca_cert, ca_key = authority
        options = ["-CA", _path(ca_cert), "-CAkey", _path(ca_key),
                   "-addext", "authorityKeyIdentifier=keyid:always",
                   "-addext", "basicConstraints=critical,CA:FALSE",
                   "-addext", "keyUsage=critical,digitalSignature",
                   "-addext", "extendedKeyUsage=serverAuth",
                   "-addext", "subjectAltName=DNS:" + name]
    else:
        raise ValueError("Unexpected certificate identity")
    remaining = deadline - monotonic()
    if remaining <= 0:
        raise TimeoutError
    subprocess.run(
        ["/usr/bin/openssl", "req", "-config", "/dev/null", "-batch", "-x509",
         "-sha256", "-newkey", "ec", "-pkeyopt", "ec_paramgen_curve:prime256v1",
         "-noenc", "-days", "1", "-subj", "/CN=" + name, "-out", _path(cert),
         "-keyout", _path(key), "-addext", "subjectKeyIdentifier=hash", *options],
        pass_fds=tuple(file.fileno() for file in (cert, key, *authority)),
        env={}, cwd="/", stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL,
        stderr=subprocess.DEVNULL, check=True, timeout=remaining)


def _context(protocol):
    context = ssl.SSLContext(protocol)
    context.minimum_version = context.maximum_version = ssl.TLSVersion.TLSv1_3
    if protocol == ssl.PROTOCOL_TLS_CLIENT:
        context.hostname_checks_common_name = False
        context.verify_flags |= ssl.VERIFY_X509_STRICT
    else:
        context.num_tickets = 0
    return context


def contexts():
    """Keep only the one-run CA in the client. Close anonymous files before I/O."""
    client = _context(ssl.PROTOCOL_TLS_CLIENT)
    servers = {}
    deadline = monotonic() + 3
    with TemporaryFile(dir="/tmp") as ca, TemporaryFile(dir="/tmp") as ca_key:
        _issue(ISSUER, ca, ca_key, deadline)
        client.load_verify_locations(cafile=_path(ca))
        for host in HOSTS:
            with TemporaryFile(dir="/tmp") as cert, TemporaryFile(dir="/tmp") as key:
                _issue(host, cert, key, deadline, (ca, ca_key))
                server = _context(ssl.PROTOCOL_TLS_SERVER)
                server.load_cert_chain(_path(cert), _path(key))
                servers[host] = server
    return client, servers


def _handshake(client, server):
    # Both endpoints are local and nonblocking. Each turn advances both peers.
    pending = [client, server]
    for _ in range(16):
        for peer in tuple(pending):
            try:
                peer.do_handshake()
            except (ssl.SSLWantReadError, ssl.SSLWantWriteError):
                continue
            pending.remove(peer)
        if not pending:
            return
    raise TimeoutError


def _utc(value):
    timestamp = ssl.cert_time_to_seconds(value)
    return datetime.fromtimestamp(timestamp, timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")


def probe(host, client, server):
    if host not in HOSTS or not client.check_hostname or client.verify_mode != ssl.CERT_REQUIRED:
        raise ValueError("Invalid TLS probe")
    left, right = socket.socketpair(socket.AF_UNIX)
    with left, right, \
            client.wrap_socket(left, server_hostname=host, do_handshake_on_connect=False) as peer, \
            server.wrap_socket(right, server_side=True, do_handshake_on_connect=False) as local:
        peer.setblocking(False)
        local.setblocking(False)
        _handshake(peer, local)
        cert = peer.getpeercert()
        der = peer.getpeercert(binary_form=True)
        if (peer.version() != "TLSv1.3" or local.version() != peer.version() or not der
                or cert["subjectAltName"] != (("DNS", host),)
                or cert["subject"] != ((("commonName", host),),)
                or cert["issuer"] != ((("commonName", ISSUER),),)):
            raise ValueError("Unexpected TLS peer")
        return {"protocol": peer.version(), "issuer": cert["issuer"][0][0][1],
                "subject": cert["subject"][0][0][1], "valid_from": _utc(cert["notBefore"]),
                "valid_to": _utc(cert["notAfter"]), "sha256": sha256(der).hexdigest()}


def main():
    try:
        if sys.argv[1:]:
            raise ValueError("No arguments expected")
        client, servers = contexts()
        evidence = {host: probe(host, client, servers[host]) for host in HOSTS}
    except (OSError, ValueError, KeyError, subprocess.SubprocessError):
        raise SystemExit("Local TLS evidence unavailable") from None
    print(json.dumps(evidence, separators=(",", ":")))


if __name__ == "__main__":
    main()
