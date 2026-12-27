"""Prepare one synthetic Windows test volume. Never install a trust anchor."""

from datetime import datetime, timedelta, timezone
from pathlib import Path
import os
import subprocess
import sys
import tempfile

sys.path.insert(0, str(Path(__file__).resolve().parent))
import replay


def generate():
    # The caller provides a new private staging directory outside the repository.
    if (not sys.flags.isolated or len(sys.argv) != 1 or os.getuid() == 0
            or os.getuid() != os.geteuid() or Path.cwd().stat().st_mode & 0o077
            or Path.cwd().stat().st_uid != os.getuid()
            or Path.cwd().resolve().is_relative_to(Path(__file__).resolve().parents[1])
            or any(Path.cwd().iterdir())):
        raise ValueError("Expected an isolated private staging directory")
    os.umask(0o077)
    out = Path.cwd() / "certs"
    out.mkdir(mode=0o700)
    now = datetime.now(timezone.utc)

    def stamp(hours):
        return (now + timedelta(hours=hours)).strftime("%Y%m%d%H%M%SZ")

    with tempfile.TemporaryDirectory(dir=out.parent) as private:
        work = Path(private)

        def openssl(*args):
            subprocess.run(["/usr/bin/openssl", *args], env={}, cwd=work, check=True,
                           timeout=10, stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL,
                           stderr=subprocess.DEVNULL)

        key = ("-newkey", "ec", "-pkeyopt", "ec_paramgen_curve:prime256v1", "-noenc")
        for ca in ("root", "other", "same-name"):
            subject = "root" if ca == "same-name" else ca
            openssl("req", "-x509", *key, "-subj", "/CN=WEBwarden " + subject,
                    "-addext", "basicConstraints=critical,CA:TRUE,pathlen:0",
                    "-addext", "keyUsage=critical,keyCertSign,cRLSign",
                    "-not_before", stamp(-96), "-not_after", stamp(96),
                    "-keyout", ca + ".key", "-out", ca + ".pem")
        openssl("x509", "-in", "root.pem", "-outform", "DER", "-out", out / "root.der")
        openssl("req", "-new", *key, "-subj", "/CN=fixture", "-keyout", out / "server.key",
                "-out", "server.csr")
        hosts = ",".join("DNS:" + name + ".test" for name in ("media", "tracker", "beacon", "manual"))
        for case in ("valid", "wrong-name", "unknown-issuer", "bad-signature", "expired", "future", "client-only"):
            ca = {"unknown-issuer": "other", "bad-signature": "same-name"}.get(case, "root")
            names = "DNS:unrelated.test" if case == "wrong-name" else hosts
            usage = "clientAuth" if case == "client-only" else "serverAuth"
            start, end = {"expired": (-72, -48), "future": (48, 72)}.get(case, (-24, 24))
            (work / "leaf.cnf").write_text(
                f"subjectAltName={names}\nbasicConstraints=critical,CA:FALSE\n"
                f"keyUsage=critical,digitalSignature\nextendedKeyUsage={usage}\n", encoding="ascii")
            openssl("x509", "-req", "-in", "server.csr", "-CA", ca + ".pem",
                    "-CAkey", ca + ".key", "-not_before", stamp(start), "-not_after", stamp(end),
                    "-extfile", "leaf.cnf", "-out", out / (case + ".pem"))
    # No CA private key is in the resulting payload.
    rows, _ = replay.reference()
    (out / "oracle.txt").write_bytes(b"".join(rows))


if __name__ == "__main__":
    generate()
