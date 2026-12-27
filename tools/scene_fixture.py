"""Receiver evidence for the fixed, isolated renderer dispatch workload."""

from contextlib import contextmanager
import os
import select
import socket
import ssl
import time

import native_fixture as native
from native_fixture import MEDIA, TRACKER, SUCCESS, remaining, require

TRACE = b"rendered=10 cancelled=7 stale=2 recovery=ok\n"


def read_exact(peer, count, deadline):
    data = bytearray()
    while len(data) < count:
        peer.settimeout(remaining(deadline))
        chunk = peer.recv(count - len(data))
        require(chunk)
        data.extend(chunk)
    return data


def hold_hello(peer, context, deadline):
    """Validate one bounded ClientHello, including SNI, without replying."""
    header = read_exact(peer, 5, deadline)
    size = int.from_bytes(header[3:], "big")
    require(header[:3] in (b"\x16\x03\x01", b"\x16\x03\x03") and 4 < size <= 8192)
    body = read_exact(peer, size, deadline)
    require(body[0] == 1 and int.from_bytes(body[1:4], "big") == size - 4)
    incoming, outgoing = ssl.MemoryBIO(), ssl.MemoryBIO()
    handshake = context.wrap_bio(incoming, outgoing, server_side=True)
    incoming.write(header + body)
    try:
        handshake.do_handshake()
    except ssl.SSLWantReadError:
        require(outgoing.pending and not incoming.pending)
        return
    raise ValueError("Unexpected handshake completion")


def expect_close(peer, deadline):
    """Reject a second request, a stalled peer, or a late shutdown."""
    peer.settimeout(remaining(deadline))
    try:
        try:
            require(peer.recv(1) == b"")
        except (BrokenPipeError, ssl.SSLEOFError):
            # OpenSSL can try to write an alert while reading an abrupt EOF.
            require(isinstance(peer, ssl.SSLSocket))
        if isinstance(peer, ssl.SSLSocket):
            # Neither a failed write nor a TLS close notification proves TCP EOF.
            require(not peer.pending())
            with socket.fromfd(peer.fileno(), socket.AF_INET, socket.SOCK_STREAM) as raw:
                raw.settimeout(remaining(deadline))
                require(raw.recv(1) == b"")
    except ConnectionResetError:
        pass
    remaining(deadline)


class Receiver:
    def __init__(self, listener, child, context):
        self.listener = listener
        self.child = child
        self.context = context
        self.port = listener.getsockname()[1]
        self.deadline = time.monotonic() + 15
        self.tcp = self.https = self.closed = self.max_cancel_us = 0

    @contextmanager
    def request(self, seq, host=MEDIA):
        require(select.select([self.listener], [], [], remaining(self.deadline))[0])
        deadline = min(self.deadline, time.monotonic() + 3)
        raw, address = self.listener.accept()
        self.tcp += 1
        with raw:
            require(address[0] == "127.0.0.1")
            names = []
            previous = self.context.sni_callback
            self.context.sni_callback = lambda _, name, __: names.append(name)
            try:
                if seq == 8:
                    hold_hello(raw, self.context, deadline)
                    require(names == [host])
                    yield raw
                    return
                raw.settimeout(remaining(deadline))
                with self.context.wrap_socket(raw, server_side=True, suppress_ragged_eofs=False) as peer:
                    require(names == [host] and peer.version() == "TLSv1.3")
                    expected = (f"GET /native/{seq} HTTP/1.1\r\nHost: {host}:{self.port}\r\n"
                                "Connection: close\r\n\r\n").encode("ascii")
                    require(read_exact(peer, len(expected), deadline) == expected and not peer.pending())
                    self.https += 1
                    yield peer
            finally:
                self.context.sni_callback = previous

    def signal(self, seq, *peers):
        # A peer already closed before the signal cannot prove cancellation.
        require(not select.select([self.listener, *peers], [], [], 0)[0])
        remaining(self.deadline)
        started = time.monotonic()
        require(self.child.stdin.write(bytes([seq])) == 1)
        return started

    def cancelled(self, opened, started, *peers):
        # Bound the entire hold as well, below the client's two-second timeout.
        deadline = min(self.deadline, opened + 1.75, started + 1)
        for peer in peers:
            expect_close(peer, deadline)
            self.closed += 1
        elapsed = int((time.monotonic() - started) * 1_000_000)
        require(0 < elapsed < 1_000_000)
        self.max_cancel_us = max(self.max_cancel_us, elapsed)

    def cancel(self, seq, host=MEDIA):
        opened = time.monotonic()
        with self.request(seq, host) as peer:
            if seq == 12:
                peer.settimeout(remaining(self.deadline))
                peer.sendall(SUCCESS[:-2])
            self.cancelled(opened, self.signal(seq, peer), peer)

    def reply(self, peer, data=SUCCESS):
        deadline = min(self.deadline, time.monotonic() + 3)
        peer.settimeout(remaining(deadline))
        peer.sendall(data)
        expect_close(peer, deadline)

    def deliver(self, seq, host=MEDIA, redirect=False):
        with self.request(seq, host) as peer:
            if seq == 11:
                self.signal(seq, peer)
            if redirect:
                self.reply(peer, (f"HTTP/1.1 302 Found\r\nLocation: https://{host}:{self.port}/native/{seq}\r\n"
                                  "Content-Length: 0\r\nConnection: close\r\n\r\n").encode("ascii"))
            else:
                self.reply(peer)

    def concurrent(self):
        opened = time.monotonic()
        with self.request(5) as first:
            self.signal(5, first)
            with self.request(6) as second:
                self.signal(6, first, second)
                with self.request(7) as sibling:
                    started = self.signal(7, first, second, sibling)
                    self.cancelled(opened, started, first, second)
                    require(not select.select([sibling], [], [], 0)[0])
                    self.reply(sibling)

    def finish(self):
        self.child.stdin.close()
        expected = TRACE
        while True:
            output = self.child.stdout
            ready = select.select([self.listener, output], [], [], remaining(self.deadline))[0]
            require(ready == [output])
            chunk = output.read(len(expected) + 1)
            if chunk == b"":
                break
            require(expected.startswith(chunk))
            expected = expected[len(chunk):]
        require(not expected and self.child.wait(timeout=remaining(self.deadline)) == 0)
        require((self.tcp, self.https, self.closed) == (20, 19, 7))


def run(context, anchor):
    native.guard()
    with native.session("--render", anchor) as (listener, child):
        os.set_blocking(child.stdin.fileno(), False)
        receiver = Receiver(listener, child, context)
        receiver.deliver(1)
        receiver.deliver(2, redirect=True)
        receiver.deliver(2)
        receiver.deliver(3)
        receiver.deliver(3, TRACKER)
        receiver.deliver(4)
        receiver.concurrent()
        receiver.cancel(8)
        receiver.cancel(9)
        receiver.deliver(10)
        receiver.deliver(11)
        receiver.cancel(12)
        receiver.deliver(13)
        receiver.cancel(14)
        receiver.deliver(15)
        receiver.deliver(16)
        receiver.cancel(16, TRACKER)
        receiver.deliver(17)
        receiver.finish()
    print(f"{TRACE.decode('ascii').strip()} tcp={receiver.tcp} https={receiver.https} "
          f"peer_closed={receiver.closed} max_cancel_us={receiver.max_cancel_us}")
