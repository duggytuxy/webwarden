"""Offline Windows runtime inventory and path checks."""

from hashlib import sha256
import os
from pathlib import Path
import subprocess
import sys
import tempfile
from unittest import TestCase, skipUnless
from unittest.mock import patch

import windows_runtime as runtime


class RecordedInventoryTests(TestCase):
    def test_exact_recorded_runtime(self):
        names = {name: pin for name, pin in runtime.FILES.items() if name.endswith(".dll")}
        names["platforms/qwindows.dll"] = runtime.FILES["platforms"]["qwindows.dll"]
        self.assertEqual(len(names), 17)
        self.assertEqual(set(runtime.FILES["platforms"]), {"qwindows.dll"})
        self.assertNotIn("libcrypto-3-x64.dll", names)
        self.assertNotIn("Qt6Network.dll", names)
        for name in ("verify-runtime.exe", "qt.conf"):
            names[name] = runtime.FILES[name]
        self.assertEqual(len(names), len(runtime.FILES))
        manifest = "".join(f"{digest}  patched/{name}\n" for name, (_, digest) in names.items())
        self.assertEqual(sha256(manifest.encode("ascii")).hexdigest(),
                         "4b4b37815495799910cd63fcf6cd641c04bb67e4898a91a87878c9c821ff3ac5")


@skipUnless(sys.platform == "linux", "The private staging check runs on Linux")
class RuntimeTests(TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.parent = Path(temp.name).resolve()
        self.root = self.parent / "stage"
        self.root.mkdir(mode=0o700)
        self.plugins = self.root / "platforms"
        self.plugins.mkdir(mode=0o700)
        self.library = self.root / "Qt6Gui.dll"
        self.plugin = self.plugins / "qwindows.dll"

        def create(path, data):
            path.write_bytes(data)
            path.chmod(0o600)
            return len(data), sha256(data).hexdigest()

        self.enterContext(patch.object(runtime, "FILES", {
            self.library.name: create(self.library, b"a" * 140000),
            self.plugins.name: {self.plugin.name: create(self.plugin, b"plugin")},
        }))

    def reject(self, path=None):
        with self.assertRaises((ValueError, OSError)):
            runtime.verify(str(self.root if path is None else path))

    def test_read_only_success(self):
        for path in (self.library, self.plugin):
            path.chmod(0o400)
        before = runtime.identity(self.library.stat())
        runtime.verify(str(self.root))
        self.assertEqual(runtime.identity(self.library.stat()), before)

    def test_same_size_corruption_and_truncation(self):
        for data in (b"tamper", b"plugi", b"plugins"):
            with self.subTest(data=data):
                self.plugin.write_bytes(data)
                self.reject()
        self.plugin.unlink()
        self.reject()

    def test_extra_entries_and_wrong_case(self):
        for name in ("Qt6Network.dll", "extra", "platforms/extra.dll", "QT6GUI.DLL", "qt.conf:old"):
            with self.subTest(name=name):
                extra = self.root / name
                extra.touch()
                self.reject()
                extra.unlink()
        self.library.rename(self.root / "qt6gui.dll")
        self.reject()

    def test_private_modes_and_hard_links(self):
        for path in (self.root, self.plugins, self.plugin, self.library):
            with self.subTest(name=path.name):
                mode = path.stat().st_mode
                path.chmod(mode | 0o040)
                self.reject()
                path.chmod(mode)
        os.link(self.library, self.parent / "second-link")
        self.reject()

    def test_refuse_redirected_paths(self):
        alias = self.parent / "alias"
        alias.symlink_to(self.parent, target_is_directory=True)
        for path in ("stage", "", "/", f"{self.root}/", f"{self.root}/../stage",
                     f"{self.parent}//stage", f"{self.parent}/./stage", alias / "stage"):
            with self.subTest(path=path):
                self.reject(path)
        for path in (self.plugin, self.plugins, self.root):
            with self.subTest(name=path.name):
                saved = self.parent / "saved"
                path.rename(saved)
                path.symlink_to(saved, target_is_directory=saved.is_dir())
                self.reject()
                path.unlink()
                saved.rename(path)

    def test_special_file_rejected_before_open(self):
        self.library.unlink()
        os.mkfifo(self.library, mode=0o600)
        with patch.object(runtime, "check_file", wraps=runtime.check_file) as check:
            self.reject()
            check.assert_called_once()

    def test_replacement_during_verification(self):
        original = runtime.check_file

        def replace_after_hash(parent, name, pin, before):
            original(parent, name, pin, before)
            if name == self.plugin.name:
                self.library.write_bytes(b"b" * 140000)

        with patch.object(runtime, "check_file", replace_after_hash):
            self.reject()

    def test_cli_rejects_without_disclosing_the_path(self):
        result = subprocess.run([sys.executable, "-BI", runtime.__file__, self.root],
                                timeout=5, capture_output=True, check=False)
        self.assertNotEqual(result.returncode, 0)
        self.assertEqual(result.stdout, b"")
        self.assertIn(b"Windows runtime rejected", result.stderr)
        self.assertNotIn(os.fsencode(self.root), result.stderr)
