"""Check renderer startup without executing a sandbox or touching host descriptors."""

from io import BytesIO
import os
from pathlib import Path
import resource
import socket
import stat
from tempfile import TemporaryDirectory
from types import SimpleNamespace
import unittest
from unittest.mock import patch

import isolation
import render_sandbox as launcher


class RendererSandboxTests(unittest.TestCase):
    def test_only_the_fixed_renderer_reuses_the_probe_boundary(self):
        library = Path("/lib64/libc.so.6")
        with patch.object(Path, "resolve", return_value=library), \
                patch.object(launcher.sys, "argv", ["render_sandbox.py"]), \
                patch.object(launcher, "require_channel") as channel, \
                patch.object(isolation, "prerequisites", return_value=[library]) as checks, \
                patch.object(launcher, "restrict_process") as limits, \
                patch.object(os, "chdir") as chdir, patch.object(os, "execve") as execute:
            launcher.main()
            expected = isolation.sandbox_command(isolation.PROBE, [library])
        channel.assert_called_once_with()
        checks.assert_called_once_with(isolation.RENDERER)
        limits.assert_called_once_with()
        chdir.assert_called_once_with("/")
        expected = [{str(isolation.PROBE): str(isolation.RENDERER), "/probe": "/renderer"}
                    .get(value, value) for value in expected]
        execute.assert_called_once_with(isolation.BWRAP, expected, {})
        self.assertEqual(expected[-2:], ["--", "/renderer"])

    def test_non_socket_or_split_channels_are_rejected(self):
        stream = SimpleNamespace(st_mode=stat.S_IFSOCK, st_dev=1, st_ino=10)
        other = SimpleNamespace(st_mode=stat.S_IFSOCK, st_dev=1, st_ino=11)
        for descriptors in ([SimpleNamespace(st_mode=stat.S_IFREG)], [stream, other]):
            with patch.object(os, "fstat", side_effect=descriptors):
                self.assertRaises(ValueError, launcher.require_channel)

    def test_only_unnamed_local_stream_is_accepted(self):
        stream = SimpleNamespace(st_mode=stat.S_IFSOCK, st_dev=1, st_ino=10)
        with patch.object(os, "fstat", return_value=stream), patch.object(os, "dup"), \
                patch.object(socket, "socket") as opened:
            channel = opened.return_value.__enter__.return_value
            channel.family, channel.type = socket.AF_UNIX, socket.SOCK_STREAM
            channel.getsockname.return_value = channel.getpeername.return_value = ""
            launcher.require_channel()
            for field, rejected in (("family", socket.AF_INET), ("type", socket.SOCK_DGRAM)):
                with patch.object(channel, field, rejected):
                    self.assertRaises(ValueError, launcher.require_channel)
            for name in ("getsockname", "getpeername"):
                with patch.object(channel, name, return_value=b"named"):
                    self.assertRaises(ValueError, launcher.require_channel)

    def test_limits_never_relax_and_extra_descriptors_are_closed(self):
        with patch.object(resource, "getrlimit", return_value=(2, resource.RLIM_INFINITY)), \
                patch.object(resource, "setrlimit") as limits, \
                patch.object(os, "open", return_value=7) as opened, \
                patch.object(os, "dup2") as dup, \
                patch.object(os, "listdir", return_value=["7", "99", "2"]), \
                patch.object(os, "closerange") as close:
            launcher.restrict_process()
        for key in (resource.RLIMIT_AS, resource.RLIMIT_FSIZE, resource.RLIMIT_CPU):
            limits.assert_any_call(key, (2, 2))
        limits.assert_any_call(resource.RLIMIT_CORE, (0, 0))
        opened.assert_called_once_with("/dev/null", os.O_WRONLY)
        dup.assert_called_once_with(7, 2)
        close.assert_called_once_with(3, 100)

    def test_no_arguments_or_fallback_after_failure(self):
        with patch.object(os, "execve") as execute, \
                patch.object(launcher.sys, "argv", ["render_sandbox.py", "/untrusted"]):
            self.assertRaises(SystemExit, launcher.main)
            execute.assert_not_called()
        with patch.object(launcher.sys, "argv", ["render_sandbox.py"]), \
                patch.object(launcher, "require_channel"), \
                patch.object(isolation, "prerequisites", return_value=[]), \
                patch.object(launcher, "restrict_process", side_effect=OSError("/private/path")), \
                patch.object(os, "execve") as execute, self.assertRaises(SystemExit) as failure:
            launcher.main()
        execute.assert_not_called()
        self.assertEqual(str(failure.exception), "Renderer confinement failed")

    def test_inventory_binds_content_and_file_identity(self):
        with TemporaryDirectory() as directory:
            binary = Path(directory) / "fixture"
            binary.write_bytes(b"one")
            with patch.object(isolation, "BWRAP", binary), \
                    patch.object(isolation, "RENDERER", binary):
                original = launcher.executable_inventory([])
                binary.write_bytes(b"two")
                self.assertNotEqual(original, launcher.executable_inventory([]))
                replacement = binary.with_name("replacement")
                replacement.write_bytes(b"one")
                replacement.replace(binary)
                self.assertNotEqual(original, launcher.executable_inventory([]))
                self.assertRaises(ValueError, launcher.executable_inventory, [binary.parent])

    def test_nested_renderer_fails_closed_on_runtime_or_namespace_change(self):
        files = [Path("/library")]
        with patch.object(launcher, "__file__", "/tools/render_sandbox.py"), \
                patch.object(Path, "resolve", return_value=Path("/tools/render_sandbox.py")), \
                patch.object(isolation, "runtime_files", return_value=files), \
                patch.object(isolation, "prerequisites") as fallback, \
                patch.object(launcher, "executable_inventory", return_value=b"fixed"), \
                patch.object(os, "getuid", return_value=10) as uid, \
                patch.object(os, "geteuid", return_value=10), \
                patch.object(Path, "cwd", return_value=Path("/")), \
                patch.object(socket, "if_nameindex", return_value=[(1, "lo")]) as interfaces, \
                patch.object(Path, "lstat", return_value=SimpleNamespace(st_mode=stat.S_IFREG)) as info:
            with patch.object(Path, "open", return_value=BytesIO(b"fixed")):
                self.assertEqual(launcher.checked_runtime(), files)
            for data in (b"", b"other", b"fixed" + bytes(1024)):
                with patch.object(Path, "open", return_value=BytesIO(data)):
                    self.assertRaises(ValueError, launcher.checked_runtime)
            with patch.object(Path, "open") as opened:
                info.return_value = SimpleNamespace(st_mode=stat.S_IFLNK)
                self.assertRaises(ValueError, launcher.checked_runtime)
                info.return_value = SimpleNamespace(st_mode=stat.S_IFREG)
                interfaces.return_value = [(1, "lo"), (2, "uplink")]
                self.assertRaises(ValueError, launcher.checked_runtime)
                interfaces.return_value = [(1, "lo")]
                uid.return_value = 0
                self.assertRaises(ValueError, launcher.checked_runtime)
                opened.assert_not_called()
            fallback.assert_not_called()
