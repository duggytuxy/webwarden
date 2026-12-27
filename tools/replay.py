"""Check each Rust round before dispatch to five local TLS endpoints."""

from concurrent.futures import ThreadPoolExecutor
from contextlib import ExitStack
from pathlib import Path
import os
import re
import select
import socket
import ssl
import subprocess
import sys
import tempfile
import time

BINARY = Path(__file__).resolve().parents[1] / "target/x86_64-unknown-linux-gnu/debug/replay"
HOSTS = {"journal": "127.0.0.1", "studio": "127.0.0.2", "tracker": "127.0.0.3",
         "beacon": "127.0.0.4", "manual": "127.0.0.5"}
ROWS = 16
RESPONSE = b"HTTP/1.1 204 No Content\r\n\r\n"
TIMEOUT = 3


def require(condition):
    if not condition:
        raise ValueError("Unexpected replay result")


def reference():
    """Compute expected decisions and wire receipts independently of Rust output."""
    rows, receipts = [], []
    revision = 0
    for epoch in range(33):
        if epoch % 4:
            revision = epoch
        for tab, site in enumerate(("journal", "journal", "studio", "studio"), 1):
            blocked = "Paused" if tab == 2 and epoch % 3 == 1 else "BlockTracker"
            expected = (("Media", "Allow", site), ("Tracker", blocked, "tracker"),
                        ("Beacon", blocked if revision % 2 else "Allow", "beacon"),
                        ("Manual", "BlockManual", "manual"))
            for name, verdict, endpoint in expected:
                if epoch == 0:
                    verdict = "Hold"
                send = int(verdict in {"Allow", "Paused"})
                rows.append(f"{epoch} {tab} {name} {revision} {verdict} {send}\n".encode("ascii"))
                if send:
                    receipts.append((endpoint, len(rows), revision))
    return rows, receipts


def dispatches(trace, expected, offset):
    require(trace == b"".join(expected))
    for sequence, row in enumerate(trace.splitlines(), offset + 1):
        _, tab, target, revision, _, allowed = row.split()
        if allowed == b"1":
            endpoint = target.decode("ascii").lower()
            if target == b"Media":
                endpoint = "journal" if int(tab) <= 2 else "studio"
            yield endpoint, sequence, int(revision)


def verify_receipts(expected, observed):
    require(observed == expected)


def contexts():
    # Keep trust local to this run. Remove both files before opening any sockets.
    client = ssl.SSLContext(ssl.PROTOCOL_TLS_CLIENT)
    server = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
    with tempfile.TemporaryDirectory(prefix="wardencore-", dir="/tmp") as directory:
        cert = Path(directory) / "cert.pem"
        key = Path(directory) / "key.pem"
        names = ",".join("IP:" + address for address in HOSTS.values())
        subprocess.run(["/usr/bin/openssl", "req", "-x509", "-newkey", "ec",
                        "-pkeyopt", "ec_paramgen_curve:prime256v1", "-noenc",
                        "-subj", "/CN=fixture", "-addext", "subjectAltName=" + names,
                        "-days", "1", "-keyout", key, "-out", cert],
                       env={}, cwd=directory, stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL,
                       stderr=subprocess.DEVNULL, timeout=TIMEOUT, check=True)
        client.load_verify_locations(cafile=cert)
        server.load_cert_chain(cert, key)
    return client, server


def pair(stack, pool, client, server, address):
    # Accept only our own client, then retire the listener before the TLS handshake.
    with socket.socket(socket.AF_INET, socket.SOCK_STREAM) as listener:
        listener.settimeout(TIMEOUT)
        listener.bind((address, 0))
        listener.listen(1)
        outgoing = stack.enter_context(socket.socket(socket.AF_INET, socket.SOCK_STREAM))
        outgoing.settimeout(TIMEOUT)
        outgoing.connect(listener.getsockname())
        incoming = stack.enter_context(listener.accept()[0])
        require(incoming.getpeername() == outgoing.getsockname())
        require(not select.select([listener], [], [], 0)[0])
        incoming.settimeout(TIMEOUT)
    left = stack.enter_context(client.wrap_socket(outgoing, server_hostname=address,
                                                  do_handshake_on_connect=False))
    right = stack.enter_context(server.wrap_socket(incoming, server_side=True,
                                                   do_handshake_on_connect=False))
    handshake = pool.submit(right.do_handshake)
    left.do_handshake()
    handshake.result(timeout=TIMEOUT)
    return left, right


def read_exact(connection, length):
    data = bytearray()
    while len(data) < length:
        chunk = connection.recv(length - len(data))
        require(chunk)
        data.extend(chunk)
    return bytes(data)


def register(pairs):
    registry = {}
    for site, (_, receiver) in pairs.items():
        local = receiver.getsockname()
        require(local[0] == HOSTS[site])
        registry[local] = site
    require(len(registry) == len(HOSTS))
    return registry


def exchange(pair_sockets, sequence, revision, registry):
    sender, receiver = pair_sockets
    host, port = sender.getpeername()
    sender.sendall(f"GET /{sequence:03}/{revision:02} HTTP/1.1\r\nHost: {host}:{port}\r\n\r\n"
                   .encode("ascii"))
    local = receiver.getsockname()
    require(local in registry)
    expected_host = f"Host: {local[0]}:{local[1]}\r\n\r\n".encode("ascii")
    header = read_exact(receiver, len(b"GET /000/00 HTTP/1.1\r\n"))
    match = re.fullmatch(rb"GET /([0-9]{3})/([0-9]{2}) HTTP/1\.1\r\n", header)
    require(match and read_exact(receiver, len(expected_host)) == expected_host)
    receiver.sendall(RESPONSE)
    require(read_exact(sender, len(RESPONSE)) == RESPONSE)
    return registry[local], int(match[1]), int(match[2])


def read_frame(stream, size, deadline):
    data = bytearray()
    while len(data) < size:
        remaining = min(TIMEOUT, deadline - time.monotonic())
        require(remaining > 0 and select.select([stream], [], [], remaining)[0])
        chunk = os.read(stream.fileno(), size - len(data))
        require(chunk)
        data.extend(chunk)
    return bytes(data)


def rounds(process, pairs, registry, expected):
    receipts = []
    deadline = time.monotonic() + 10
    for offset in range(0, len(expected), ROWS):
        frame = expected[offset:offset + ROWS]
        trace = read_frame(process.stdout, sum(map(len, frame)), deadline)
        for site, sequence, revision in dispatches(trace, frame, offset):
            require(time.monotonic() < deadline)
            receipts.append(exchange(pairs[site], sequence, revision, registry))
        # Publish the next candidate only after this round has finished on the wire.
        require(process.stdin.write(bytes([offset // ROWS])) == 1)
    process.stdin.close()
    require(process.wait(timeout=TIMEOUT) == 0 and not process.stdout.read(1))
    return receipts


def replay(expected):
    client, server = contexts()
    with ThreadPoolExecutor(max_workers=1) as pool, ExitStack() as stack:
        pairs = {site: pair(stack, pool, client, server, ip) for site, ip in HOSTS.items()}
        registry = register(pairs)
        with subprocess.Popen([BINARY, "--step"], stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                              stderr=subprocess.STDOUT, env={}, cwd="/", bufsize=0) as process:
            try:
                receipts = rounds(process, pairs, registry, expected)
            finally:
                if process.poll() is None:
                    process.kill()
        # TLS shutdown also rejects unread application data on either side.
        for sender, receiver in pairs.values():
            require(not sender.pending() and not receiver.pending())
            closed = pool.submit(receiver.unwrap)
            stack.enter_context(sender.unwrap())
            stack.enter_context(closed.result(timeout=TIMEOUT))
    return receipts


def check():
    expected, receipts = reference()
    observed = replay(expected)
    verify_receipts(receipts, observed)
    media = sum(site in {"journal", "studio"} for site, _, _ in observed)
    print(f"decisions={len(expected)} received={len(observed)} media={media} "
          f"withheld={len(expected) - len(observed)} unexpected=0")


def main():
    if len(sys.argv) != 1:
        raise SystemExit("The replay takes no arguments")
    try:
        check()
    except (OSError, ValueError, RuntimeError, subprocess.SubprocessError):
        raise SystemExit("Local HTTPS replay failed") from None


if __name__ == "__main__":
    main()
