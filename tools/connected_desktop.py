"""Prepare one private local TLS fixture, or open the trusted Linux window."""

from pathlib import Path
import os
import shutil
import signal
import stat
import subprocess
import sys
import tempfile


ROOT = Path(__file__).resolve().parents[1]
TOOLS = ROOT / "tools"


def private(directory):
    meta = directory.stat()
    if (not stat.S_ISDIR(meta.st_mode) or directory != directory.resolve()
            or meta.st_uid != os.getuid() or meta.st_mode & 0o077):
        raise ValueError("Expected a private owner-only directory")


def material(output, *, negative=False):
    private(output)
    if output.is_relative_to(ROOT) or any(output.iterdir()):
        raise ValueError("Use a new empty directory outside this checkout")
    with tempfile.TemporaryDirectory(dir=output) as temp:
        # Keep the CA key, CSRs and alternate certificates outside the app.
        def run(*cmd):
            subprocess.run(cmd, check=True, timeout=30, cwd=temp, env={},
                           stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL,
                           stderr=subprocess.DEVNULL)

        run("/usr/bin/python3", "-BI", TOOLS / "windows_certificates.py")
        certs = Path(temp) / "certs"
        leaf = "wrong-name.pem" if negative else "valid.pem"
        run("/usr/bin/openssl", "x509", "-in", certs / leaf,
            "-outform", "DER", "-out", output / "leaf.der")
        run("/usr/bin/openssl", "pkcs8", "-topk8", "-nocrypt", "-in", certs / "server.key",
            "-outform", "DER", "-out", output / "leaf.pk8")
        shutil.copyfile(certs / "root.der", output / "root.der")


def stop_session(signum, _frame):
    # Unwind the active temporary directory. Repeated signals must not
    # interrupt cleanup. SIGKILL and host crashes still require inspection.
    for sig in (signal.SIGTERM, signal.SIGHUP):
        signal.signal(sig, signal.SIG_IGN)
    raise SystemExit(128 + signum)


def launch():
    # The browser build directory and its ancestors are trusted. Never copy
    # a command from a user-controlled path or modify the persistent build.
    for sig in (signal.SIGTERM, signal.SIGHUP):
        signal.signal(sig, stop_session)
    source = ROOT / "build" / "connected"
    private(source)
    with tempfile.TemporaryDirectory(prefix="ww-session-", dir="/tmp") as name:
        session = Path(name)
        material(session)
        for binary in ("WEBwarden", "WardenCore"):
            path = source / binary
            meta = path.lstat()
            if (not stat.S_ISREG(meta.st_mode) or meta.st_uid != os.getuid()
                    or meta.st_mode & 0o077 or not meta.st_mode & stat.S_IXUSR):
                raise ValueError("Unexpected desktop binary")
            shutil.copyfile(path, session / binary)
            (session / binary).chmod(0o700)
        # Keep the desktop socket and user interface settings. The application
        # can only request its built-in peer. Never pass addresses or arguments.
        keep = ("DISPLAY", "XAUTHORITY", "XDG_RUNTIME_DIR", "WAYLAND_DISPLAY",
                "XDG_SESSION_TYPE", "XDG_CURRENT_DESKTOP", "LANG")
        env = {key: os.environ[key] for key in keep if key in os.environ}
        if not (env.get("DISPLAY") or env.get("WAYLAND_DISPLAY")):
            raise ValueError("A local graphical session is required")
        if env.get("DISPLAY") and "XAUTHORITY" not in env:
            authority = Path.home() / ".Xauthority"
            if authority.is_absolute() and authority.is_file():
                env["XAUTHORITY"] = str(authority)
        env.update(PATH="/usr/bin", HOME=name, TMPDIR=name)
        subprocess.run([session / "WEBwarden"], cwd=session, env=env, check=True,
                       stdin=subprocess.DEVNULL)


def main():
    if not sys.flags.isolated or os.getuid() == 0 or os.getuid() != os.geteuid():
        raise ValueError("Run as an ordinary user with python3 -I")
    os.umask(0o077)
    if len(sys.argv) == 1:
        launch()
    elif sys.argv[1:] in (["--stage"], ["--stage-wrong-name"]):
        material(Path.cwd(), negative=sys.argv[1] == "--stage-wrong-name")
    else:
        raise ValueError("Unexpected desktop options")


if __name__ == "__main__":
    main()
