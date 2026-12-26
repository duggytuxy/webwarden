"""Verify and stage the offline NETwarden preinstall for WEBwarden."""
import hashlib
import io
import json
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory
import zipfile

ROOT = Path(__file__).resolve().parents[1]
VERSION = "0.2.14"
CRX = f"netwarden-{VERSION}.crx"
KEY = "netwarden-release.asc"
SIGNER = "D137DDFC74D367F3F4F2BBAF53620CB3A2E49B81"
EXTENSION_ID = "cabfdgebfbmllpfkbnjebfggmgidngkp"
# Reassess permissions, content scripts and external access on every manifest change.
MANIFEST_SHA256 = "172964eb22f380b737b0f9d2aa41e6018a0cc64055bad68d40c292d3228bccff"
DIGESTS = {
    CRX: "a3421633530ebf66b986d678199365cc169e0a1ebad890c0188fb3036f10398d",
    CRX + ".asc": "e2dc73c2acf8a6931d6f0ea89399d35a2f5af1c2ea419f6b76ca22fd915ec26e",
    KEY: "543350dae8a43a186b16b58558b29bd45110b50fbecb9edb4803829a89fa4914",
    "LICENSE": "9a80e0fdc4a72eb3999f785b7bc4aab6442596ed403242f2535176129a083c2a",
}


def verify_signature(files):
    with TemporaryDirectory() as home:
        sig = Path(home) / "package.asc"
        sig.write_bytes(files[CRX + ".asc"])
        gpg = ["gpg", "--no-options", "--homedir", home, "--batch", "--no-tty",
               "--no-auto-key-retrieve", "--no-autostart", "--quiet"]
        subprocess.run([*gpg, "--import"], input=files[KEY], check=True, stderr=subprocess.PIPE)
        status = subprocess.check_output(
            [*gpg, "--status-fd", "1", "--verify", sig, "-"], input=files[CRX], stderr=subprocess.PIPE)
        lines = status.splitlines()
        signers = [line.split()[2] for line in lines if line.startswith(b"[GNUPG:] VALIDSIG ")]
        if signers != [SIGNER.encode()] or any(
            line.startswith((b"[GNUPG:] EXP", b"[GNUPG:] REV", b"[GNUPG:] KEYEXPIRED"))
            for line in lines
        ):
            raise ValueError("Expected one valid signature from the NETwarden release key")


def check_identity(crx):
    # Match the single RSA proof and SignedData layout in this pinned release.
    header_size = int.from_bytes(crx[8:12], "little")
    header = crx[12:12 + header_size]
    proof = bytes.fromhex("12 ac 06 0a a6 03")
    if crx[:8] != b"Cr24\x03\0\0\0" or not header.startswith(proof):
        raise ValueError("Unexpected NETwarden CRX3 header")
    public_key = header[len(proof):len(proof) + 422]
    raw_id = hashlib.sha256(public_key).digest()[:16]
    extension_id = raw_id.hex().translate(str.maketrans("0123456789abcdef", "abcdefghijklmnop"))
    if extension_id != EXTENSION_ID or not header.endswith(bytes.fromhex("82 f1 04 12 0a 10") + raw_id):
        raise ValueError("Unexpected NETwarden extension ID")


def verify():
    """Authenticate all inputs before reading the embedded browser manifest."""
    source = ROOT / "bundled" / "netwarden"
    files = {}
    for name, digest in DIGESTS.items():
        path = source / name
        if path.is_symlink() or not path.is_file() or path.stat().st_size > 1_000_000:
            raise ValueError(f"Invalid NETwarden input {name}")
        files[name] = path.read_bytes()
        if hashlib.sha256(files[name]).hexdigest() != digest:
            raise ValueError(f"NETwarden checksum mismatch for {name}")
    verify_signature(files)
    check_identity(files[CRX])
    with zipfile.ZipFile(io.BytesIO(files[CRX])) as package:
        raw_manifest = package.read("manifest.json")
        if hashlib.sha256(raw_manifest).hexdigest() != MANIFEST_SHA256:
            raise ValueError("NETwarden manifest changed. Review permissions before bundling.")
        manifest = json.loads(raw_manifest)
        messages = json.loads(package.read("_locales/en/messages.json"))
        if (manifest["manifest_version"] != 3 or manifest["version"] != VERSION
                or manifest["name"] != "__MSG_extensionName__" or manifest["default_locale"] != "en"
                or messages["extensionName"]["message"] != "NETwarden"
                or package.read("LICENSE") != files["LICENSE"]):
            raise ValueError("Unexpected NETwarden manifest or license")
        entries = (manifest["background"]["service_worker"], manifest["action"]["default_popup"],
                   manifest["options_ui"]["page"])
        if entries != ("background.js", "popup.html", "options.html") or not all(
            package.read(name) for name in entries
        ):
            raise ValueError("Unexpected NETwarden entry points")
    return files


def stage():
    files = verify()
    info = {
        "type": "extension", "id": EXTENSION_ID, "version": VERSION,
        "package": CRX, "sha256": DIGESTS[CRX],
        "install_by_default": True, "user_can_disable": True,
        "user_can_remove": True, "private_browsing_by_default": False,
    }
    files["preinstall.json"] = (json.dumps(info, indent=2) + "\n").encode()
    parent = ROOT
    for part in ("build", "extensions"):
        parent /= part
        if parent.is_symlink():
            raise ValueError(f"Unexpected symlink at {parent}")
        parent.mkdir(exist_ok=True)
    target = parent / "netwarden"
    if target.is_symlink():
        raise ValueError("Invalid NETwarden build destination")
    if target.exists():
        if ({p.name for p in target.iterdir()} != files.keys()
                or any(p.is_symlink() or not p.is_file() or p.stat().st_size != len(files[p.name])
                       or p.read_bytes() != files[p.name] for p in target.iterdir())):
            raise ValueError("NETwarden build directory differs. Use a clean build tree.")
        return target
    with TemporaryDirectory(dir=parent) as temp:
        for name, data in files.items():
            (Path(temp) / name).write_bytes(data)
        Path(temp).rename(target)
    return target


if __name__ == "__main__":
    try:
        print(f"Staged NETwarden {VERSION} in {stage()}")
    except (ValueError, OSError, subprocess.CalledProcessError) as error:
        raise SystemExit(f"Cannot stage NETwarden. {error}") from error
