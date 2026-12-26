"""Prepare and verify WEBwarden release metadata with Git and GnuPG."""
import argparse
import hashlib
from pathlib import Path
import re
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[1]
KEY = ROOT / "keys/webwarden-signing.asc"
SIGNER = "A4BDB7E907342B8886AE7768AED0BCD4DD901701"
SUMS = "SHA256SUMS"
SIGNATURE = SUMS + ".asc"


def version():
    value = (ROOT / "VERSION").read_bytes()
    if not re.fullmatch(rb"(?:0|[1-9][0-9]*)(?:\.(?:0|[1-9][0-9]*)){2}\n", value):
        raise ValueError("VERSION must contain MAJOR.MINOR.PATCH with a final newline")
    return value.decode("ascii").strip()


def git(*args):
    return subprocess.check_output(["git", "--no-replace-objects", *args], cwd=ROOT)


def verify_signature(signature, data):
    """Use a fresh keyring and require the dedicated signing key."""
    with tempfile.TemporaryDirectory() as home:
        sig = Path(home) / "signature.asc"
        sig.write_bytes(signature)
        gpg = ["gpg", "--no-options", "--homedir", home, "--batch", "--no-tty",
               "--no-auto-key-retrieve", "--no-autostart"]
        subprocess.run([*gpg, "--quiet", "--import", KEY], check=True)
        status = subprocess.check_output(
            [*gpg, "--status-fd", "1", "--verify", sig, "-"], input=data)
        valid = [line.split()[2] for line in status.splitlines()
                 if line.startswith(b"[GNUPG:] VALIDSIG ")]
        if valid != [SIGNER.encode()] or any(
            line.startswith((b"[GNUPG:] EXP", b"[GNUPG:] REV",
                             b"[GNUPG:] KEYEXPIRED")) for line in status.splitlines()
        ):
            raise ValueError("Expected one valid signature from the WEBwarden key")


def verify_tag(name):
    if name != "v" + version():
        raise ValueError("Tag does not match VERSION")
    if git("cat-file", "blob", "HEAD:VERSION") != (ROOT / "VERSION").read_bytes():
        raise ValueError("VERSION differs from the signed revision")
    ref = "refs/tags/" + name
    if git("cat-file", "-t", ref) != b"tag\n":
        raise ValueError("Expected an annotated tag")
    tag = git("cat-file", "tag", ref)
    required = (b"object " + git("rev-parse", "HEAD") + b"type commit\ntag "
                + name.encode() + b"\n")
    marker = b"-----BEGIN PGP SIGNATURE-----"
    body, sep, sig = tag.partition(marker)
    if not body.startswith(required) or not body.endswith(b"\n") or not sep:
        raise ValueError("Signed tag must name this version and point to HEAD")
    verify_signature(sep + sig, body)


def checksums(directory):
    if directory.is_symlink() or not directory.is_dir():
        raise ValueError("Expected a release directory")
    pattern = r"webwarden-" + re.escape(version()) + r"[.-][a-zA-Z0-9][a-zA-Z0-9._-]*"
    lines = []
    for path in sorted(directory.iterdir()):
        if path.is_symlink() or not path.is_file():
            raise ValueError("Only regular files are allowed")
        if path.name in (SUMS, SIGNATURE):
            continue
        if not re.fullmatch(pattern, path.name) or path.stat().st_size == 0:
            raise ValueError("Unexpected or empty release artifact")
        with path.open("rb") as stream:
            digest = hashlib.file_digest(stream, "sha256").hexdigest()
        lines.append(f"{digest}  {path.name}\n")
    if not lines or (len(lines) == 1 and lines[0].endswith(f"  webwarden-{version()}.source\n")):
        raise ValueError("No release artifacts")
    return "".join(lines).encode("ascii")


def provenance():
    name = "v" + version()
    verify_tag(name)
    return (f"webwarden-{version()}.source",
            b"tag " + name.encode() + b"\ncommit " + git("rev-parse", "HEAD"))


def prepare(directory):
    source, record = provenance()
    checksums(directory)
    if any((directory / f).exists() for f in (SUMS, SIGNATURE, source)):
        raise ValueError("Existing release metadata in staging directory")
    with (directory / source).open("xb") as output:
        output.write(record)
    data = checksums(directory)
    with (directory / SUMS).open("xb") as output:
        output.write(data)


def verify(directory):
    expected = checksums(directory)
    with (directory / SUMS).open("rb") as stream:
        if stream.read(len(expected) + 1) != expected:
            raise ValueError("Artifact list or checksum mismatch")
    signature = directory / SIGNATURE
    if signature.stat().st_size > 65536:
        raise ValueError("Oversized signature")
    verify_signature(signature.read_bytes(), expected)
    source, record = provenance()
    with (directory / source).open("rb") as stream:
        if stream.read(len(record) + 1) != record:
            raise ValueError("Release does not match the signed source revision")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("command", choices=["tag", "prepare", "verify"])
    parser.add_argument("target", help="Tag name or release directory")
    args = parser.parse_args()
    if args.command == "tag":
        verify_tag(args.target)
    elif args.command == "prepare":
        prepare(Path(args.target))
    else:
        verify(Path(args.target))
    print("Release metadata check completed.")


if __name__ == "__main__":
    try:
        main()
    except (OSError, ValueError, subprocess.CalledProcessError) as error:
        raise SystemExit(f"Release check failed. {error}") from error
