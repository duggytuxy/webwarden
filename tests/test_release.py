"""Exercise release validation without using Git, a keyring or a signing key."""
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

import release


class ReleaseTests(unittest.TestCase):
    def setUp(self):
        root = Path(self.enterContext(TemporaryDirectory()))
        self.enterContext(patch.object(release, "ROOT", root))
        self.version = root / "VERSION"
        self.version.write_bytes(b"1.2.3\n")
        self.dist = root / "dist"
        self.dist.mkdir()
        self.asset = self.dist / "webwarden-1.2.3.tar.gz"
        self.asset.write_bytes(b"abc")
        self.source = self.dist / "webwarden-1.2.3.source"
        self.sums = self.dist / "SHA256SUMS"
        self.signature = self.dist / "SHA256SUMS.asc"
        self.head = b"a" * 40 + b"\n"
        self.body = b"object " + self.head + b"type commit\ntag v1.2.3\n\nRelease\n"
        self.sig = b"-----BEGIN PGP SIGNATURE-----\nfixture\n"
        ref = "refs/tags/v1.2.3"
        self.outputs = {("cat-file", "blob", "HEAD:VERSION"): b"1.2.3\n",
                        ("cat-file", "-t", ref): b"tag\n",
                        ("cat-file", "tag", ref): self.body + self.sig,
                        ("rev-parse", "HEAD"): self.head}
        self.enterContext(patch.object(release, "git", side_effect=lambda *args: self.outputs[args]))
        self.verify = self.enterContext(patch.object(release, "verify_signature"))

    def test_wrong_version_in_commit(self):
        self.outputs["cat-file", "blob", "HEAD:VERSION"] = b"1.2.4\n"
        self.assertRaises(ValueError, release.verify_tag, "v1.2.3")
        self.verify.assert_not_called()

    def test_source_alone_is_not_an_artifact(self):
        self.asset.rename(self.source)
        self.assertRaises(ValueError, release.checksums, self.dist)

    def test_strict_version(self):
        for value in (b"1.2.3", b"01.2.3\n", b"1.2\n", b"1.2.3-rc1\n", b"1.2.3\r\n"):
            with self.subTest(value=value), self.assertRaises(ValueError):
                self.version.write_bytes(value)
                release.version()

    def test_tag_verifies_exact_bytes(self):
        release.verify_tag("v1.2.3")
        self.verify.assert_called_once_with(self.sig, self.body)

    def test_wrong_version_or_lightweight_tag(self):
        self.assertRaises(ValueError, release.verify_tag, "v1.2.4")
        self.outputs["cat-file", "-t", "refs/tags/v1.2.3"] = b"commit\n"
        self.assertRaises(ValueError, release.verify_tag, "v1.2.3")
        self.verify.assert_not_called()

    def test_unsigned_or_mismatched_tag(self):
        for tag in (self.body, self.body.replace(b"1.2.3", b"1.2.4") + self.sig,
                    self.body.replace(self.head, b"b" * 40 + b"\n") + self.sig):
            with self.subTest(tag=tag):
                self.outputs["cat-file", "tag", "refs/tags/v1.2.3"] = tag
                self.assertRaises(ValueError, release.verify_tag, "v1.2.3")
        self.verify.assert_not_called()

    def test_invalid_artifacts(self):
        self.asset.unlink()
        self.assertRaises(ValueError, release.checksums, self.dist)
        for name, data in (("webwarden-1.2.2.zip", b"x"), ("webwarden-1.2.3.zip", b"")):
            path = self.dist / name
            path.write_bytes(data)
            self.assertRaises(ValueError, release.checksums, self.dist)
            path.unlink()
        self.asset.symlink_to(self.version)
        self.assertRaises(ValueError, release.checksums, self.dist)

    def test_release_round_trip(self):
        release.prepare(self.dist)
        self.assertEqual(self.source.read_bytes(), b"tag v1.2.3\ncommit " + self.head)
        digest = b"ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        self.assertTrue(self.sums.read_bytes().endswith(digest + b"  webwarden-1.2.3.tar.gz\n"))
        self.signature.write_bytes(b"fixture")
        release.verify(self.dist)
        self.verify.assert_any_call(b"fixture", self.sums.read_bytes())

    def test_existing_metadata_is_preserved(self):
        for path in (self.source, self.sums, self.signature):
            path.write_bytes(b"existing")
            self.assertRaises(ValueError, release.prepare, self.dist)
            self.assertEqual(path.read_bytes(), b"existing")
            path.unlink()

    def test_modified_artifact_manifest_or_signature_size(self):
        release.prepare(self.dist)
        self.signature.write_bytes(b"fixture")
        self.verify.reset_mock()
        for path, data in ((self.asset, b"abcd"), (self.sums, self.sums.read_bytes() + b"x"),
                           (self.signature, b"x" * 65537)):
            original = path.read_bytes()
            path.write_bytes(data)
            self.assertRaises(ValueError, release.verify, self.dist)
            path.write_bytes(original)
        self.verify.assert_not_called()

    def test_manifest_cannot_override_tag_provenance(self):
        release.prepare(self.dist)
        self.source.write_bytes(b"tag v1.2.3\ncommit " + b"b" * 40 + b"\n")
        self.sums.write_bytes(release.checksums(self.dist))
        self.signature.write_bytes(b"fixture")
        self.assertRaises(ValueError, release.verify, self.dist)


class SignatureTests(unittest.TestCase):
    def test_require_one_valid_expected_signer(self):
        valid = b"[GNUPG:] VALIDSIG " + release.SIGNER.encode() + b"\n"
        with patch.object(release, "subprocess") as commands:
            commands.check_output.return_value = valid
            release.verify_signature(b"fixture", b"data")
            for status in (b"", valid + valid, b"[GNUPG:] VALIDSIG OTHER\n",
                           valid + b"[GNUPG:] EXPKEYSIG\n", valid + b"[GNUPG:] REVKEYSIG\n"):
                with self.subTest(status=status):
                    commands.check_output.return_value = status
                    self.assertRaises(ValueError, release.verify_signature, b"fixture", b"data")
