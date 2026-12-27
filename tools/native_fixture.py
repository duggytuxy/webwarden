"""One private IPv4 listener per fixed WardenCore HTTPS experiment."""

from contextlib import contextmanager
import os
import select
import socket
import ssl
import struct
import subprocess
import sys
import time

MODES = ("--controls", "--early", "--render", "--comparison", "--cycle", "--boundaries", "--bad-certificate")
MEDIA = "media.test"
TRACKER = "tracker.test"
SUCCESS = b"HTTP/1.1 204 No Content\r\nConnection: close\r\n\r\n"
BOUNDARIES = (
    (MEDIA, 1), (MEDIA, 2), (MEDIA, 3), (TRACKER, 3), (MEDIA, 4), (MEDIA, 6),
    (MEDIA, 5), (MEDIA, 5), (MEDIA, 5), (MEDIA, 5), (MEDIA, 7),
)


def require(ok):
    if not ok:
        raise ValueError("Unexpected native fixture result")


def guard():
    require(sys.flags.isolated and os.getuid() == os.geteuid() != 0
            and os.getgid() == os.getegid() and socket.if_nameindex() == [(1, "lo")])


def start(mode, port, anchor):
    """Return a live child. The caller owns its pipes, deadline and cleanup."""
    guard()
    require(mode in MODES and 1024 <= port <= 65535)
    require(isinstance(anchor, bytes) and 1 <= len(anchor) <= 4096)
    frame = struct.pack("!HH", port, len(anchor)) + anchor
    child = subprocess.Popen(["/network", mode], env={}, cwd="/", bufsize=0, close_fds=True,
                             stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL)
    try:
        # Fail on a full pipe or short write instead of stalling during bootstrap.
        os.set_blocking(child.stdin.fileno(), False)
        require(child.stdin.write(frame) == len(frame))
        os.set_blocking(child.stdin.fileno(), True)
        return child
    except BaseException:
        with child:
            child.kill()
        raise


def cycle_events(oracle):
    require(0 < len(oracle) <= 32768)
    rows = oracle.splitlines()
    require(len(rows) == 528)
    events = []
    for sequence, row in enumerate(rows, 1):
        _, _, destination, _, _, bit = row.split()
        require(destination in (b"Media", b"Tracker", b"Beacon", b"Manual") and bit in (b"0", b"1"))
        if bit == b"1":
            require(destination != b"Manual")
            events.append((destination.decode("ascii").lower() + ".test", sequence))
    require(len(events) == 180)
    return events


def response(mode, host, port, seq):
    if mode != "--boundaries" or host != MEDIA or seq == 7:
        return SUCCESS
    if seq == 6:
        return b"HTTP/1.1 200 OK\r\nX-Size: " + b"x" * 256
    destination = {1: TRACKER, 2: "manual.test", 3: TRACKER, 4: "unknown.test", 5: MEDIA}[seq]
    return (f"HTTP/1.1 302 Found\r\nLocation: https://{destination}:{port}/native/{seq}\r\n"
            "Content-Length: 0\r\nConnection: close\r\n\r\n").encode("ascii")


def remaining(deadline):
    seconds = deadline - time.monotonic()
    if seconds <= 0:
        raise TimeoutError("Native fixture timed out")
    return seconds


def exchange(stream, deadline, mode, host, port, seq):
    expected = (f"GET /native/{seq} HTTP/1.1\r\nHost: {host}:{port}\r\n"
                "Connection: close\r\n\r\n").encode("ascii")
    request = bytearray()
    while len(request) < len(expected):
        stream.settimeout(remaining(deadline))
        chunk = stream.recv(256)
        request.extend(chunk)
        require(chunk and expected.startswith(request))
    require(not stream.pending())
    stream.settimeout(remaining(deadline))
    stream.sendall(response(mode, host, port, seq))


def receive(listener, context, mode, event, deadline):
    host, seq = event
    names = []
    context.sni_callback = lambda _, name, __: names.append(name)
    cutoff = min(deadline, time.monotonic() + 3)
    with listener.accept()[0] as raw:
        raw.settimeout(remaining(cutoff))
        with context.wrap_socket(raw, server_side=True, do_handshake_on_connect=False) as stream:
            try:
                stream.do_handshake()
            except ssl.SSLError:
                # The child independently requires rustls InvalidCertificate.
                require(mode == "--bad-certificate" and names == [host])
                return
            require(names == [host] and mode != "--bad-certificate" and stream.version() == "TLSv1.3")
            exchange(stream, cutoff, mode, host, listener.getsockname()[1], seq)


@contextmanager
def session(mode, anchor):
    """Keep the loopback listener alive until the child has been reaped."""
    guard()
    with socket.socket(socket.AF_INET, socket.SOCK_STREAM) as listener:
        listener.bind(("127.0.0.1", 0))
        port = listener.getsockname()[1]
        listener.listen(4)
        listener.setblocking(False)
        with start(mode, port, anchor) as child:
            try:
                yield listener, child
                require(not select.select([listener], [], [], 0)[0])
            finally:
                if child.poll() is None:
                    child.kill()


def check_session(mode, context, anchor, events, expected):
    """Drain the child's trace concurrently with its ordered socket exchanges."""
    calls = 0
    trace = bytearray()
    deadline = time.monotonic() + 15
    with session(mode, anchor) as (listener, child):
        child.stdin.close()
        while True:
            ready = select.select([listener, child.stdout], [], [], remaining(deadline))[0]
            if listener in ready:
                require(calls < len(events))
                receive(listener, context, mode, events[calls], deadline)
                calls += 1
            if child.stdout in ready:
                data = child.stdout.read(4096)
                if not data:
                    break
                trace.extend(data)
                require(expected.startswith(trace))
        require(child.wait(timeout=remaining(deadline)) == 0)
        require(calls == len(events) and trace == expected)


def check_refusal(anchor, phase):
    """An invalid phase or stalled TLS peer must never produce a dispatch plan."""
    require(phase in (b"", b"\x02", b"\x01"))
    with session("--comparison", anchor) as (listener, child):
        start_time = time.monotonic()
        deadline = start_time + 5
        if phase:
            require(child.stdin.write(phase) == 1)
        child.stdin.close()
        if phase == b"\x01":
            require(select.select([listener], [], [], remaining(deadline))[0])
            with listener.accept()[0] as peer:
                peer.settimeout(remaining(deadline))
                require(peer.recv(1) == b"\x16")
                # Withhold the TLS response until the client enforces its own deadline.
                require(child.wait(timeout=remaining(deadline)) == 1)
                require(1.5 <= time.monotonic() - start_time <= 5)
        else:
            require(child.wait(timeout=remaining(deadline)) == 1)
        require(select.select([child.stdout], [], [], remaining(deadline))[0])
        require(child.stdout.read(1) == b"")


def run(trust, oracle):
    guard()
    events = cycle_events(oracle)
    context, anchor = trust()
    check_session("--cycle", context, anchor, events, oracle)
    check_session("--boundaries", context, anchor, BOUNDARIES,
                  b"redirects=checked closed=denied stale=denied recovery=ok\n")
    # The policy record is independent from the side effects we require.
    # No navigation in the three warning cases can reach the listener.
    controls = []
    for seq in (*range(2, 18), 21):
        controls.append((MEDIA, seq))
        if seq in (5, 6, 8, 11):
            controls.extend(((TRACKER, seq), ("beacon.test", seq)))
    check_session("--controls", context, anchor, controls, b"controls=21 recovery=ok\n")
    wrong_name, matching_anchor = trust(negative=True)
    require(matching_anchor != anchor)
    # The two local authorities have the same subject but different signing keys.
    for server, reason in ((wrong_name, b"wrong-name"), (context, b"bad-signature")):
        check_session("--bad-certificate", server, matching_anchor, [(MEDIA, 1)],
                      b"certificate=" + reason + b"\n")
    for phase in (b"\x02", b"", b"\x01"):
        check_refusal(anchor, phase)
    print(f"native=528 tcp={len(events)} https={len(events)} withheld={528 - len(events)} "
          f"boundary_exchanges={len(BOUNDARIES)} rejected_certificates=2")
    print(f"controls=21 https={len(controls)} warnings=3")
