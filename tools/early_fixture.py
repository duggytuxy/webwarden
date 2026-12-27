"""Observe cancellation during TCP connect and before the first HTTP write."""

import os
import re
import select
import socket
import time

import native_fixture as native
from native_fixture import MEDIA, remaining, require
import scene_fixture as scene


def pending(port, guard_port):
    """Match only this x86_64 Linux loopback listener in the private namespace."""
    endpoint = f"0100007F:{port:04X}"
    guard = f"0100007F:{guard_port:04X}"
    with open("/proc/net/tcp", encoding="ascii") as table:
        data = table.read(262145)
    require(len(data) <= 262144 and data.endswith("\n"))
    rows = data.splitlines()
    require(rows[0].split()[:4] == ["sl", "local_address", "rem_address", "st"])
    clients, server = [], []
    for row in rows[1:]:
        fields = row.split()
        require(len(fields) >= 10)
        local, remote, state = fields[1:4]
        if local == endpoint:
            server.append((remote, state))
        if remote == endpoint:
            clients.append((local, state))
    # LISTEN plus exactly the established guard, in both directions.
    require(sorted(server) == [("00000000:0000", "0A"), (guard, "01")])
    require(clients.count((guard, "01")) == 1)
    clients.remove((guard, "01"))
    if clients:
        require(len(clients) == 1)
        local, state = clients[0]
        require(state == "02" and re.fullmatch(r"0100007F:[0-9A-F]{4}", local)
                and local not in (guard, endpoint, "0100007F:0000"))
    return bool(clients)


def read_marker(child, expected, deadline):
    require(select.select([child.stdout], [], [], remaining(deadline))[0])
    require(child.stdout.read(1) == expected)


def cancel(child, signal, marker, deadline):
    require(not select.select([child.stdout], [], [], 0)[0])
    remaining(deadline)
    started = time.monotonic()
    require(child.stdin.write(signal) == 1)
    deadline = min(deadline, started + 1)
    read_marker(child, marker, deadline)
    elapsed = int((time.monotonic() - started) * 1_000_000)
    require(0 < elapsed < 1_000_000)
    remaining(deadline)
    return elapsed, deadline


def connect(listener, child):
    # A single queued loopback connection fills a zero backlog on this kernel.
    address = listener.getsockname()
    require(address[0] == "127.0.0.1")
    listener.listen(0)
    with socket.socket(socket.AF_INET, socket.SOCK_STREAM) as guard:
        guard.settimeout(1)
        guard.connect(address)
        ports = address[1], guard.getsockname()[1]
        require(not pending(*ports))
        # Include the initial SYN and the final state check in a window shorter
        # than the 100 ms timeout. A completed timeout must never count as a win.
        deadline = time.monotonic() + 0.080
        require(child.stdin.write(b"S") == 1)
        while True:
            # Avoid racing the first kernel table walk with socket insertion.
            time.sleep(min(0.001, remaining(deadline)))
            if pending(*ports):
                break
        elapsed, deadline = cancel(child, b"1", b"C", deadline)
        require(not pending(*ports))
        raw, origin = listener.accept()
        with raw:
            require(origin == guard.getsockname())
        require(not select.select([listener, child.stdout], [], [], 0)[0])
        remaining(deadline)
    listener.listen(4)
    return elapsed


def prewrite(listener, child, context):
    deadline = time.monotonic() + 1.75
    require(child.stdin.write(b"T") == 1)
    ready = select.select([listener, child.stdout], [], [], remaining(deadline))[0]
    require(ready == [listener])
    raw, origin = listener.accept()
    with raw:
        require(origin[0] == "127.0.0.1")
        names = []
        previous = context.sni_callback
        context.sni_callback = lambda _, name, __: names.append(name)
        try:
            raw.settimeout(remaining(deadline))
            with context.wrap_socket(raw, server_side=True, suppress_ragged_eofs=False) as peer:
                require(names == [MEDIA] and peer.version() == "TLSv1.3")
                read_marker(child, b"W", deadline)
                require(not peer.pending() and not select.select([listener, peer], [], [], 0)[0])
                elapsed, deadline = cancel(child, b"2", b"D", deadline)
                scene.expect_close(peer, deadline)
                return elapsed
        finally:
            context.sni_callback = previous


def run(context, anchor):
    native.guard()
    with native.session("--early", anchor) as (listener, child):
        os.set_blocking(child.stdin.fileno(), False)
        first = connect(listener, child)
        second = prewrite(listener, child, context)
        require(not select.select([listener, child.stdout], [], [], 0)[0])
        receiver = scene.Receiver(listener, child, context)
        receiver.deadline = time.monotonic() + 3
        require(child.stdin.write(b"R") == 1)
        child.stdin.close()
        receiver.deliver(3)
        for marker in (b"O", b"K", b"\n", b""):
            read_marker(child, marker, receiver.deadline)
        require(child.wait(timeout=remaining(receiver.deadline)) == 0)
    print(f"early=pending,prewrite http=0 recovery=1 "
          f"connect_cancel_us={first} prewrite_cancel_us={second}")
