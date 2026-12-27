"""Run repository checks and offline Python tests."""
from pathlib import Path
import re
from hashlib import sha256
import struct
import subprocess
import sys
import tempfile
import tomllib
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import netwarden
import release

ROOT = release.ROOT


def require(condition, reason):
    if not condition:
        raise SystemExit(reason)


def check_artwork():
    for concept in ("orbit", "summit", "dusk"):
        sizes = {"logo": (1254, 1254)}
        for theme in ("light", "dark"):
            sizes[f"social-{theme}"] = (1280, 640)
            sizes[f"banner-{theme}"] = (1600, 480)
        for name, size in sizes.items():
            path = ROOT / "branding" / concept / (name + ".png")
            with path.open("rb") as stream:
                header = stream.read(26)
            require(header[:16] == b"\x89PNG\r\n\x1a\n\x00\x00\x00\rIHDR"
                    and struct.unpack(">II", header[16:24]) == size, f"Bad PNG header in {path}")
            if name.startswith("social-"):
                require(path.stat().st_size < 1_000_000, f"Social image too large in {path}")
            if name == "logo":
                require(header[25] == 6, f"Expected RGBA in {path}")


def check_key():
    with tempfile.TemporaryDirectory() as home:
        output = subprocess.check_output(
            ["gpg", "--no-options", "--batch", "--homedir", home, "--no-autostart",
             "--with-colons", "--show-keys", release.KEY])
        fingerprints = [row.split(b":")[9] for row in output.splitlines() if row.startswith(b"fpr:")]
        require(fingerprints == [release.SIGNER.encode()], "Unexpected signing key")


def check_files():
    tracked = set(release.git("ls-files", "-z").decode().split("\0")) - {""}
    require("AGENTS.md" not in tracked and "/AGENTS.md" in
            (ROOT / ".gitignore").read_text().splitlines(), "Local instructions must stay private")
    for name in tracked:
        path = ROOT / name
        require(not path.is_symlink() and path.is_file(), f"Unexpected path {name}")
        if name == "ui/jakarta.woff2":
            require(sha256(path.read_bytes()).hexdigest() ==
                    "153fc85b70298beeb1d61a5f723331649e7f23bb77302a66e61cb3e2fbdb5e79"
                    and "ui/OFL-plusjakartasans.txt" in tracked, "Check the UI font and its license")
            continue
        if path.suffix == ".png" or name == f"bundled/netwarden/{netwarden.CRX}":
            continue
        data = path.read_text(encoding="utf-8")
        require("\u2014" not in data, f"Unsupported punctuation in {name}")
        require("-----BEGIN PGP " + "PRIVATE KEY BLOCK-----" not in data, "Private key detected")
        if path.suffix == ".md":
            for link in re.findall(r'\]\(([^)]+)\)|(?:src|srcset)="([^"]+)"', data):
                dest = (link[0] or link[1]).split("#", 1)[0]
                if dest and not dest.startswith("https://"):
                    target = (path.parent / dest).resolve().relative_to(ROOT)
                    require(str(target) in tracked, f"Missing target {dest} in {name}")
    require("version-" + release.version() + "-" in (ROOT / "README.md").read_text(),
            "Version badge is out of date")
    package = tomllib.loads((ROOT / "Cargo.toml").read_text())["package"]
    locked = tomllib.loads((ROOT / "Cargo.lock").read_text())["package"]
    require(package["name"] == "wardencore" and package["version"] == release.version()
            and package["license"] == "MIT" and package["publish"] is False,
            "WardenCore metadata does not match the local laboratory")
    require(locked == [{"name": "wardencore", "version": release.version()}],
            "Review the Rust dependencies and version before changing the lockfile")
    native = tomllib.loads((ROOT / "native/Cargo.toml").read_text())
    require(native["package"]["name"] == "wardencore-network"
            and native["package"]["version"] == release.version()
            and native["package"]["license"] == "MIT" and native["package"]["publish"] is False
            and native["lints"]["rust"]["unsafe_code"] == "forbid",
            "Review the native service metadata")
    require(native["dependencies"] == {
        "wardencore": {"path": ".."},
        "socket2": {"version": "=0.6.7", "default-features": False},
        "rustls": {"version": "=0.23.49", "default-features": False, "features": ["std", "ring"]},
    } and native["target"] == {"cfg(unix)": {"dependencies": {"libc": "=0.2.192"}}}
            and sha256((ROOT / "native/Cargo.lock").read_bytes()).hexdigest()
            == "d219e3ce7420aa3c6a443842be8bdeabcc16e0a5ab90132c6322302001532e9d",
            "Review native dependencies, feature choices and advisory ranges before a lock change")
    require((ROOT / "LICENSE").read_text().startswith("MIT License\n"), "Expected the MIT License")


if __name__ == "__main__":
    check_files()
    check_artwork()
    check_key()
    suite = unittest.defaultTestLoader.discover(str(ROOT / "tests"))
    require(suite.countTestCases() > 0, "No tests found")
    require(unittest.TextTestRunner(verbosity=2).run(suite).wasSuccessful(), "Tests failed")
    print(f"WEBwarden {release.version()} checks passed.")
