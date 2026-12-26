"""Test the signed NETwarden package and offline preinstall contract."""
import hashlib
import json
from pathlib import Path
import shutil
import subprocess
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

import netwarden


class NetwardenTests(unittest.TestCase):
    def setUp(self):
        self.root = Path(self.enterContext(TemporaryDirectory()))
        self.source = self.root / "bundled" / "netwarden"
        shutil.copytree(netwarden.ROOT / "bundled" / "netwarden", self.source, symlinks=True)
        self.enterContext(patch.object(netwarden, "ROOT", self.root))
        self.output = self.root / "build" / "extensions" / "netwarden"

    def test_signed_preinstall_and_repeat_build(self):
        self.assertEqual(netwarden.stage(), self.output)
        self.assertEqual(netwarden.stage(), self.output)
        for name in netwarden.DIGESTS:
            self.assertEqual((self.output / name).read_bytes(), (self.source / name).read_bytes())
        info = json.loads((self.output / "preinstall.json").read_bytes())
        self.assertEqual(info, {
            "id": "cabfdgebfbmllpfkbnjebfggmgidngkp", "type": "extension",
            "version": "0.2.14", "package": "netwarden-0.2.14.crx",
            "sha256": hashlib.sha256((self.output / netwarden.CRX).read_bytes()).hexdigest(),
            "install_by_default": True, "user_can_disable": True, "user_can_remove": True,
            "private_browsing_by_default": False,
        })

    def test_modified_inputs(self):
        for name in netwarden.DIGESTS:
            with self.subTest(name=name):
                path = self.source / name
                original = path.read_bytes()
                path.write_bytes(original + b"bad")
                self.assertRaisesRegex(ValueError, "checksum mismatch", netwarden.stage)
                path.write_bytes(original)
        self.assertFalse(self.output.exists())

    def test_signature_covers_exact_package(self):
        files = netwarden.verify()
        files[netwarden.CRX] += b"bad"
        self.assertRaises(subprocess.CalledProcessError, netwarden.verify_signature, files)

    def test_unexpected_signer_identity_or_manifest(self):
        for field in ("SIGNER", "EXTENSION_ID", "MANIFEST_SHA256"):
            with self.subTest(field=field), patch.object(netwarden, field, "other"):
                self.assertRaises(ValueError, netwarden.stage)
                self.assertFalse(self.output.exists())

    def test_existing_build_and_redirected_output(self):
        self.output.mkdir(parents=True)
        existing = self.output / "preinstall.json"
        existing.write_bytes(b"existing")
        self.assertRaises(ValueError, netwarden.stage)
        self.assertEqual(existing.read_bytes(), b"existing")
        saved = self.output.with_name("saved")
        self.output.rename(saved)
        self.output.symlink_to(saved)
        self.assertRaises(ValueError, netwarden.stage)
        self.assertEqual((saved / "preinstall.json").read_bytes(), b"existing")
