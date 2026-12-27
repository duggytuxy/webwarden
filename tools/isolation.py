"""Check Linux namespace isolation with a fixed, locally built probe."""

import os
from pathlib import Path
import select
import socket
import stat
import subprocess
import sys
import tempfile

BWRAP = Path("/usr/bin/bwrap")
BUILD = Path(__file__).resolve().parents[1] / "target/x86_64-unknown-linux-gnu/debug"
PROBE = BUILD / "isolation_probe"
RENDERER = BUILD / "renderer"
PROGRAMS = {PROBE: "/probe", RENDERER: "/renderer"}
REPORT = b"pid=1 marker=hidden scratch=ok host-loopback=refused local-bind=ok\n"


def require_file(path, owner):
    info = path.lstat()
    if (not stat.S_ISREG(info.st_mode) or info.st_uid != owner
            or info.st_mode & (stat.S_ISUID | stat.S_ISGID | 0o022)
            or "security.capability" in os.listxattr(path)):
        raise ValueError(f"Unexpected ownership, permissions or type for {path.name}")


def runtime_files():
    # Bind individual system files. Never execute a binary to discover its dependencies.
    multiarch = Path("/lib/x86_64-linux-gnu")
    lib = multiarch if multiarch.is_dir() else Path("/lib64")
    return [Path("/lib64/ld-linux-x86-64.so.2"), lib / "libc.so.6", lib / "libgcc_s.so.1"]


def prerequisites(program=PROBE):
    if sys.platform != "linux" or os.uname().machine != "x86_64":
        raise ValueError("This probe requires x86_64 Linux with glibc")
    if os.getuid() == 0 or os.getuid() != os.geteuid() or os.getgid() != os.getegid():
        raise ValueError("Run as an ordinary unprivileged user")
    if program not in PROGRAMS:
        raise ValueError("Unexpected sandbox program")
    require_file(BWRAP, 0)
    require_file(program, os.getuid())
    if program.resolve(strict=True) != program:
        raise ValueError("Unexpected symbolic link in the program path")

    runtime = runtime_files()
    for path in runtime:
        require_file(path.resolve(strict=True), 0)
    return runtime


def sandbox_command(program, runtime):
    executable = PROGRAMS[program]
    command = [
        str(BWRAP), "--die-with-parent", "--new-session", "--clearenv", "--chdir", "/",
        "--unshare-user", "--disable-userns", "--assert-userns-disabled",
        "--unshare-pid", "--as-pid-1", "--unshare-net", "--unshare-ipc", "--unshare-uts",
        "--cap-drop", "ALL", "--ro-bind", str(program), executable,
    ]
    for path in runtime:
        command.extend(["--ro-bind", str(path.resolve(strict=True)), str(path)])
    command.extend(["--size", "1048576", "--tmpfs", "/tmp", "--remount-ro", "/",
                    "--", executable])
    return command


def run_probe(runtime, directory, port):
    command = sandbox_command(PROBE, runtime) + [directory, str(port)]
    result = subprocess.run(command, cwd="/", env={}, close_fds=True, timeout=5,
                            stdin=subprocess.DEVNULL, capture_output=True)
    if result.returncode or result.stderr or result.stdout != REPORT:
        raise ValueError("Bubblewrap or the probe failed to confirm isolation")


def check():
    runtime = prerequisites()
    with tempfile.TemporaryDirectory(prefix="webwarden-", dir="/tmp") as directory, \
            socket.socket(socket.AF_INET, socket.SOCK_STREAM) as listener:
        marker = Path(directory) / "marker"
        marker.write_bytes(b"host")
        listener.bind(("127.0.0.1", 0))
        listener.listen(1)
        listener.settimeout(1)
        address = listener.getsockname()
        with socket.socket(socket.AF_INET, socket.SOCK_STREAM) as client:
            client.settimeout(1)
            client.connect(address)
            with listener.accept()[0] as peer:
                if client.getsockname() != peer.getpeername() or marker.read_bytes() != b"host":
                    raise ValueError("Host control check failed")

        run_probe(runtime, marker.parent.name, address[1])
        if marker.read_bytes() != b"host" or select.select([listener], [], [], 0)[0]:
            raise ValueError("Host marker changed or host listener received a connection")


def main():
    if len(sys.argv) != 1:
        raise SystemExit("The isolation check takes no arguments")
    try:
        check()
    except subprocess.TimeoutExpired:
        raise SystemExit("Isolation check timed out") from None
    except OSError as error:
        raise SystemExit(f"Isolation check failed with OS error {error.errno}") from None
    except RuntimeError:
        raise SystemExit("Isolation check failed to resolve a required path") from None
    except ValueError as error:
        raise SystemExit(f"Isolation check failed. {error}") from None
    print(REPORT.decode("ascii").strip())


if __name__ == "__main__":
    main()
