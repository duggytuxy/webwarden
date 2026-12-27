"""Start the fixed Linux renderer on one anonymous, bidirectional broker channel."""

import hashlib
import os
from pathlib import Path
import resource
import socket
import stat
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import isolation

LIMITS = {
    resource.RLIMIT_CORE: 0,
    resource.RLIMIT_AS: 256 * 1024 * 1024,
    resource.RLIMIT_FSIZE: 1024 * 1024,
    resource.RLIMIT_CPU: 5,
}


def require_channel():
    incoming = os.fstat(0)
    if not stat.S_ISSOCK(incoming.st_mode) or not os.path.samestat(incoming, os.fstat(1)):
        raise ValueError("Expected a single broker channel")
    with socket.socket(fileno=os.dup(0)) as channel:
        if (channel.family != socket.AF_UNIX or channel.type != socket.SOCK_STREAM
                or channel.getsockname() or channel.getpeername()):
            raise ValueError("Expected an unnamed local stream")


def executable_inventory(runtime):
    """Match the read-only files to those verified by the host before unsharing."""
    rows = []
    for path in (isolation.BWRAP, isolation.RENDERER, *runtime):
        target = path.resolve(strict=True)
        info = target.stat()
        if not stat.S_ISREG(info.st_mode):
            raise ValueError("Invalid executable")
        with target.open("rb") as stream:
            digest = hashlib.file_digest(stream, "sha256").hexdigest()
        rows.append(f"{info.st_dev} {info.st_ino} {info.st_mode} {digest}\n")
    return "".join(rows).encode("ascii")


def checked_runtime():
    if Path(__file__).resolve() != Path("/tools/render_sandbox.py"):
        return isolation.prerequisites(isolation.RENDERER)
    # The outer user namespace does not map host root. Requiring a specific
    # overflow UID here would accept other unmapped owners as well.
    runtime = isolation.runtime_files()
    inventory = Path("/tools/renderer.inventory")
    if (os.getuid() == 0 or os.getuid() != os.geteuid() or os.getgid() != os.getegid()
            or Path.cwd() != Path("/") or socket.if_nameindex() != [(1, "lo")]
            or not stat.S_ISREG(inventory.lstat().st_mode)):
        raise ValueError("Renderer environment mismatch")
    with inventory.open("rb") as stream:
        if stream.read(1025) != executable_inventory(runtime):
            raise ValueError("Renderer runtime mismatch")
    return runtime


def restrict_process():
    for key, ceiling in LIMITS.items():
        limit = min([ceiling] + [n for n in resource.getrlimit(key)
                                 if n != resource.RLIM_INFINITY])
        resource.setrlimit(key, (limit, limit))

    # The Rust driver duplicates one socket as stdin and stdout. Discard all
    # other access before exec, even descriptors above a lowered soft limit.
    null = os.open("/dev/null", os.O_WRONLY)
    os.dup2(null, 2)
    os.closerange(3, max(map(int, os.listdir("/proc/self/fd"))) + 1)


def main():
    if len(sys.argv) != 1 or not sys.flags.isolated:
        raise SystemExit("Expected an isolated invocation with no arguments")
    try:
        require_channel()
        runtime = checked_runtime()
        command = isolation.sandbox_command(isolation.RENDERER, runtime)
        restrict_process()
        os.chdir("/")
        os.execve(isolation.BWRAP, command, {})
    except (OSError, ValueError, RuntimeError):
        raise SystemExit("Renderer confinement failed") from None


if __name__ == "__main__":
    main()
