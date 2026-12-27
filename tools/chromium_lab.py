"""Launch the pinned reference in a temporary Linux network and filesystem."""

import json
import os
from pathlib import Path
import re
import subprocess
import sys
import tempfile

sys.path.insert(0, str(Path(__file__).resolve().parent))
import isolation
import netwarden
import replay
import render_sandbox

CHROMIUM = Path("/usr/lib64/chromium-browser/chromium-browser")
SESSION = Path(__file__).with_name("reference_session.py").resolve()


NETWORK = isolation.BUILD.parent / "release" / "wardencore-network"
FIXTURE = SESSION.with_name("native_fixture.py")
NATIVE_REPORT = (b"native=528 tcp=180 https=180 withheld=348 boundary_exchanges=11 "
                 b"rejected_certificates=2\ncontrols=21 https=25 warnings=3\n")


def command(root, native_only=False):
    args = [str(isolation.BWRAP), "--die-with-parent", "--new-session",
            "--unshare-user", "--unshare-pid", "--unshare-ipc", "--unshare-uts",
            "--unshare-net", "--cap-drop", "ALL", "--clearenv", "--chdir", "/tmp",
            "--setenv", "HOME", "/tmp/home", "--setenv", "PATH", "/usr/bin",
            "--setenv", "LANG", "C.UTF-8", "--proc", "/proc", "--dev", "/dev",
            "--tmpfs", "/dev/shm", "--size", "536870912", "--tmpfs", "/tmp",
            "--dir", "/tmp/home", "--symlink", "usr/bin", "/bin",
            "--symlink", "usr/lib64", "/lib64", "--symlink", "usr/lib", "/lib"]
    for path in ("/usr/bin", "/usr/lib64", "/usr/lib", "/usr/share/fonts",
                 "/usr/share/fontconfig", "/usr/share/zoneinfo", "/usr/share/crypto-policies",
                 "/usr/share/glib-2.0", "/etc/fonts", "/etc/crypto-policies", "/etc/ld.so.cache",
                 "/etc/pki/tls/openssl.cnf", "/etc/pki/tls/openssl.d", "/etc/pki/tls/fips_local.cnf"):
        args.extend(["--ro-bind", path, path])
    if native_only:
        for path, target in (
            (SESSION.with_name("early_fixture.py"), "/early_fixture.py"),
            (SESSION.with_name("scene_fixture.py"), "/scene_fixture.py"),
            (Path(isolation.__file__), "/tools/isolation.py"),
            (Path(render_sandbox.__file__), "/tools/render_sandbox.py"),
            (root / "renderer.inventory", "/tools/renderer.inventory"),
            (isolation.RENDERER, "/target/x86_64-unknown-linux-gnu/debug/renderer"),
        ):
            args.extend(["--ro-bind", str(path), target])
    args.extend(["--ro-bind", str(root / "passwd"), "/etc/passwd",
                 "--ro-bind", str(root / "hosts"), "/etc/hosts",
                 "--ro-bind", str(root / "extensions"), "/usr/share/chromium/extensions",
                 "--ro-bind", str(root / "oracle"), "/oracle",
                 "--ro-bind", str(NETWORK), "/network",
                 "--ro-bind", str(FIXTURE), "/native_fixture.py",
                 "--ro-bind", str(SESSION), "/session.py",
                 "--remount-ro", "/", "--", "/usr/bin/python3", "-I", "/session.py"])
    if native_only:
        args.append("--native")
    return args


def run(native_only=False):
    if os.getuid() == 0 or os.getuid() != os.geteuid() or os.getgid() != os.getegid():
        raise ValueError("An unprivileged user is required")
    isolation.require_file(isolation.BWRAP, 0)
    isolation.require_file(NETWORK, os.getuid())
    if NETWORK.resolve(strict=True) != NETWORK:
        raise ValueError("Unexpected network service path")
    if not native_only:
        isolation.require_file(CHROMIUM, 0)
        files = netwarden.verify()
    with tempfile.TemporaryDirectory(dir="/tmp") as directory:
        root = Path(directory)
        if native_only:
            runtime = isolation.prerequisites(isolation.RENDERER)
            (root / "renderer.inventory").write_bytes(render_sandbox.executable_inventory(runtime))
        (root / "oracle").write_bytes(b"".join(replay.reference()[0]) if native_only else b"")
        (root / "passwd").write_text(f"lab:x:{os.getuid()}:{os.getgid()}::/tmp/home:/bin/false\n")
        (root / "hosts").write_text("127.0.0.1 localhost\n")
        extensions = root / "extensions"
        extensions.mkdir()
        if not native_only:
            (extensions / netwarden.CRX).write_bytes(files[netwarden.CRX])
            preference = {"external_crx": "/usr/share/chromium/extensions/" + netwarden.CRX,
                          "external_version": netwarden.VERSION}
            (extensions / (netwarden.EXTENSION_ID + ".json")).write_text(json.dumps(preference))
        session = subprocess.run(command(root, native_only), cwd="/", env={}, stdin=subprocess.DEVNULL,
                                 capture_output=True, check=True, timeout=60)
        if session.stderr:
            raise ValueError("Unexpected sandbox diagnostics")
        if native_only:
            print(native_report(session.stdout), end="")
        else:
            print(report(session.stdout), end="")


def native_report(data):
    scene = (rb"rendered=10 cancelled=7 stale=2 recovery=ok tcp=20 https=19 "
             rb"peer_closed=7 max_cancel_us=[1-9][0-9]{0,5}\n")
    early = (rb"early=pending,prewrite http=0 recovery=1 "
             rb"connect_cancel_us=(?:[1-9][0-9]{0,3}|[1-7][0-9]{4}) prewrite_cancel_us=[1-9][0-9]{0,5}\n")
    if len(data) > 384 or not re.fullmatch(re.escape(NATIVE_REPORT) + scene + early, data):
        raise ValueError("Invalid native report")
    return data.decode("ascii")


def report(data):
    """Allow only the documented fields through the sandbox boundary."""
    phases = ("enable", "enabled_reload", "pause", "paused_reload", "resume", "resumed_reload")
    rows = [rb"browser=Chrome/[0-9]{1,4}(?:\.[0-9]{1,6}){3} extension=NETwarden-0\.2\.14"]
    for phase in phases:
        paused = phase in ("pause", "paused_reload")
        browser = b"111011101000" if paused else b"1000" * 3
        core = b"111010001000" if paused else b"1000" * 3
        session = rb"[1-9][0-9]{0,4}" if paused else b"0"
        rows.append(phase.encode("ascii") + b" netwarden=" + browser + b" wardencore=" + core
                    + rb" dynamic=[1-9][0-9]{0,4} session=" + session)
    rows.extend([rb"sampled_renderers=(?:[2-9]|[1-9][0-9]{1,2}) summed_rss_kib=[1-9][0-9]{0,9}"
                 rb" seccomp=2 no_new_privs=1 caps=0",
                 rb"validated=72 matched=68 scoped_pause_differences=4 controls=24 receipts=84"])
    if len(data) > 2048 or not re.fullmatch(b"\n".join(rows) + b"\n", data):
        raise ValueError("Incomplete comparison")
    return data.decode("ascii")


def main():
    if sys.argv[1:] not in ([], ["--native"]) or not sys.flags.isolated:
        raise SystemExit("Run python3 -I tools/chromium_lab.py [--native]")
    try:
        run(sys.argv[1:] == ["--native"])
    except (OSError, ValueError, RuntimeError, subprocess.SubprocessError):
        failure = "Native network check failed" if sys.argv[1:] else "Chromium reference check failed"
        raise SystemExit(failure) from None


if __name__ == "__main__":
    main()
