"""Check the launch contract without requiring namespaces or a live listener."""

from pathlib import Path
import stat
import subprocess
from types import SimpleNamespace
import unittest
from unittest.mock import patch

import isolation


class IsolationTests(unittest.TestCase):
    def test_fixed_command_and_no_inherited_access(self):
        library = Path("/lib64/libc.so.6")
        with patch.object(Path, "resolve", return_value=library), \
                patch.object(subprocess, "run") as run:
            run.return_value = subprocess.CompletedProcess([], 0, isolation.REPORT, b"")
            isolation.run_probe([library], "webwarden-test", 54321)
        run.assert_called_once()
        (command,), options = run.call_args
        self.assertEqual(options, dict(cwd="/", env={}, close_fds=True, timeout=5,
                                       stdin=subprocess.DEVNULL, capture_output=True))
        self.assertEqual(command[0], "/usr/bin/bwrap")
        self.assertEqual(command[-4:], ["--", "/probe", "webwarden-test", "54321"])
        for flag in ("--unshare-user", "--unshare-pid", "--unshare-net", "--unshare-ipc",
                     "--unshare-uts", "--disable-userns", "--assert-userns-disabled",
                     "--die-with-parent", "--new-session", "--clearenv", "--as-pid-1"):
            self.assertIn(flag, command)
        self.assertFalse({"--bind", "--dev", "--proc", "--share-net", "--cap-add",
                          "--not-a-security-boundary"}.intersection(command))
        mounts = [command[i + 1:i + 3] for i, flag in enumerate(command) if flag == "--ro-bind"]
        self.assertEqual(mounts, [[str(isolation.PROBE), "/probe"], [str(library), str(library)]])
        self.assertEqual(command[command.index("--cap-drop") + 1], "ALL")
        self.assertEqual(command[-8:-4], ["--tmpfs", "/tmp", "--remount-ro", "/"])

    def test_missing_sandbox_and_timeout_have_no_fallback(self):
        for error in (FileNotFoundError(), subprocess.TimeoutExpired("bwrap", 5)):
            with self.subTest(error=error), patch.object(subprocess, "run", side_effect=error) as run:
                self.assertRaises(type(error), isolation.run_probe, [], "webwarden-test", 54321)
                run.assert_called_once()

    def test_malformed_or_failed_probe_cannot_pass(self):
        for status, output, error in ((1, isolation.REPORT, b""), (0, b"", b""),
                                      (0, isolation.REPORT + b"extra", b""),
                                      (0, isolation.REPORT, b"warning")):
            result = subprocess.CompletedProcess([], status, output, error)
            with self.subTest(result=result), patch.object(subprocess, "run", return_value=result):
                self.assertRaises(ValueError, isolation.run_probe, [], "webwarden-test", 54321)

    def test_refuse_privileged_or_replaceable_executables(self):
        for mode, owner, attrs in ((stat.S_IFLNK, 0, []), (stat.S_IFREG | stat.S_ISUID, 0, []),
                                   (stat.S_IFREG | 0o002, 0, []), (stat.S_IFREG, 1000, []),
                                   (stat.S_IFREG, 0, ["security.capability"])):
            info = SimpleNamespace(st_mode=mode, st_uid=owner)
            with self.subTest(info=info), patch.object(Path, "lstat", return_value=info), \
                    patch.object(isolation.os, "listxattr", return_value=attrs):
                self.assertRaises(ValueError, isolation.require_file, isolation.BWRAP, 0)

    def test_os_errors_do_not_expose_private_paths(self):
        error = FileNotFoundError(2, "private reason", "/home/private-account/probe")
        with patch.object(isolation.sys, "argv", ["isolation.py"]), \
                patch.object(isolation, "check", side_effect=error), \
                self.assertRaises(SystemExit) as failure:
            isolation.main()
        self.assertEqual(str(failure.exception), "Isolation check failed with OS error 2")
