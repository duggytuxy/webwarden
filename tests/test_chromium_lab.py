"""Offline checks for the disposable Chromium reference. No browser needed here."""

from pathlib import Path
import unittest
from unittest.mock import Mock, patch

import chromium_lab as outer
import reference_session as ref


class ChromiumTests(unittest.TestCase):
    def test_isolated_launch_only(self):
        with patch.object(ref.os, "posix_spawn") as spawn, patch.object(ref, "trust") as trust:
            self.assertRaises(ValueError, ref.Browser)
            spawn.assert_not_called()
            trust.assert_not_called()
        args = outer.command(Path("/fixture"))
        for flag in ("--unshare-user", "--unshare-pid", "--unshare-net", "--unshare-ipc",
                     "--clearenv", "--die-with-parent", "--new-session", "--remount-ro"):
            self.assertIn(flag, args)
        self.assertEqual(args[args.index("--cap-drop") + 1], "ALL")
        self.assertEqual(args[-4:], ["--", "/usr/bin/python3", "-I", "/session.py"])
        self.assertFalse({"--share-net", "--bind", "/home"}.intersection(args))

    def test_browser_flags_keep_tls_and_process_sandbox(self):
        with patch.object(ref, "guard"), patch.object(ref, "trust", return_value=(None, None)), \
                patch.object(ref.os, "pipe", side_effect=[(3, 4), (5, 6)]), \
                patch.object(ref.os, "close"), patch.object(ref.os, "posix_spawn") as spawn:
            ref.Browser()
        flags = spawn.call_args.args[1]
        self.assertIn("--remote-debugging-pipe", flags)
        self.assertIn("--user-data-dir=/tmp/profile", flags)
        self.assertFalse(any(flag.startswith(("--no-sandbox", "--disable-setuid-sandbox",
                                             "--ignore-certificate-errors", "--disable-web-security",
                                             "--remote-debugging-port", "--allow-insecure-localhost"))
                             for flag in flags))

    def test_first_tab_pause_differs_only_on_the_same_origin_sibling(self):
        def decisions(engine):
            return "".join(ref.expectations(step, engine) for step in range(1, 7))

        browser, core = decisions("browser"), decisions("core")
        self.assertEqual((len(browser), browser.count("1"), core.count("1")), (72, 26, 22))
        self.assertEqual([pos for pos, pair in enumerate(zip(browser, core, strict=True))
                          if pair[0] != pair[1]], [29, 30, 41, 42])
        for plan in (browser, core):
            self.assertEqual(plan[::4], "1" * 18)
            self.assertEqual(plan[3::4], "0" * 18)

    def test_unexpected_receipts_fail(self):
        receipts = ref.wanted_receipts()
        self.assertEqual(len(receipts), 84)
        self.assertEqual(sum(path.startswith("/page/") for _, path in receipts), 12)
        ref.verify_receipts(receipts)
        for index in range(len(receipts)):
            self.assertRaises(ValueError, ref.verify_receipts, receipts[:index] + receipts[index + 1:])
            self.assertRaises(ValueError, ref.verify_receipts, receipts[:index + 1] + receipts[index:])
        for extra in [("manual.test", "/probe/browser/3/0"), ("tracker.test", "/probe/core/4/1")]:
            self.assertRaises(ValueError, ref.verify_receipts, [extra] + receipts[1:])
        self.assertRaises(ValueError, ref.verify_receipts, receipts[:2][::-1] + receipts[2:])

    def test_only_a_correlated_client_block_counts(self):
        browser = Mock()
        browser.events = []
        browser.evaluate.side_effect = lambda *_: browser.events.extend(events) or -1
        request = dict(method="Network.requestWillBeSent", sessionId="a",
                       params=dict(requestId="1", request=dict(url="https://tracker.test:8443/test")))
        failure = dict(method="Network.loadingFailed", sessionId="a",
                       params=dict(requestId="1", errorText="net::ERR_BLOCKED_BY_CLIENT"))
        tls = dict(failure, params=dict(requestId="1", errorText="net::ERR_CERT_COMMON_NAME_INVALID"))
        args = (browser, "a", 8443, "tracker.test", "/test")
        events = [request, failure]
        self.assertFalse(ref.browser_request(*args))
        for events in [[], [failure], [request, tls], [request, failure, failure],
                       [request, dict(failure, sessionId="b")],
                       [dict(request, params=dict(request["params"], requestId="2")), failure]]:
            self.assertRaises(ValueError, ref.browser_request, *args)
        events = [request, tls]
        self.assertFalse(ref.browser_request(*args, bad_name=True))
        browser.evaluate.side_effect = None
        browser.evaluate.return_value = 204
        self.assertRaises(ValueError, ref.browser_request, *args, bad_name=True)

    def test_report_and_errors_cannot_echo_private_paths(self):
        lines = ["browser=Chrome/159.0.8154.112 extension=NETwarden-0.2.14"]
        for index, phase in enumerate(ref.PHASES, 1):
            session = int(index in (3, 4))
            lines.append(f"{phase} netwarden={ref.expectations(index, 'browser')} "
                         f"wardencore={ref.expectations(index, 'core')} dynamic=20 session={session}")
        lines.extend(["sampled_renderers=8 summed_rss_kib=1000 seccomp=2 no_new_privs=1 caps=0",
                      "validated=72 matched=68 scoped_pause_differences=4 controls=24 receipts=84"])
        text = "\n".join(lines) + "\n"
        self.assertEqual(outer.report(text.encode()), text)
        for invalid in ("private-path\n" + text, text[1:], text + text, text.replace("68", "69"),
                        text.replace("renderers=8", "renderers=1"), text.replace("kib=1000", "kib=0"),
                        text.replace("session=1", "session=0"), text.replace("session=0", "session=1"),
                        text.replace("wardencore=1110", "wardencore=1000"),
                        text.replace("netwarden=1000", "netwarden=1010")):
            self.assertRaises(ValueError, outer.report, invalid.encode())
        with patch.object(outer, "run", side_effect=OSError("/home/private-account")), \
                patch.object(outer.sys, "argv", ["chromium_lab.py"]), \
                self.assertRaises(SystemExit) as failure:
            outer.main()
        self.assertEqual(str(failure.exception), "Chromium reference check failed")

class NativeSessionTests(unittest.TestCase):
    def test_only_the_private_service_sends_on_the_core_path(self):
        for native_only in (True, False):
            args = outer.command(Path("/fixture"), native_only)
            for path in ("/network", "/native_fixture.py", "/oracle"):
                self.assertEqual(args[args.index(path) - 2], "--ro-bind")
            self.assertNotIn("/plan", args)
            self.assertIn("--unshare-net", args)
            self.assertNotIn("--share-net", args)
            self.assertEqual(args[-1], "--native" if native_only else "/session.py")

    def test_phase_uses_one_byte_and_accepts_fragmented_flags(self):
        child = Mock()
        child.stdin.write.return_value = 1
        child.stdout.read.side_effect = [b"1110", b"10001", b"000"]
        with patch.object(ref.select, "select", return_value=([child.stdout], [], [])):
            self.assertEqual(ref.native_phase(child, 3), ref.expectations(3, "core"))
        child.stdin.write.assert_called_once_with(b"\x03")

    def test_bad_reply_or_timeout_never_counts_as_a_block(self):
        child = Mock()
        child.stdin.write.return_value = 1
        for parts in ([b""], [b"1000", b""], [b"1" * 11 + b"x"]):
            child.stdout.read.side_effect = parts
            with patch.object(ref.select, "select", return_value=([child.stdout], [], [])):
                self.assertRaises(ValueError, ref.native_phase, child, 1)
        with patch.object(ref.select, "select", return_value=([], [], [])):
            self.assertRaises(ValueError, ref.native_phase, child, 1)
        child.stdin.write.return_value = 0
        self.assertRaises(ValueError, ref.native_phase, child, 1)

    def test_no_fallback_on_missing_service_or_failed_sandbox(self):
        with patch.object(outer.isolation, "require_file", side_effect=[None, OSError()]), \
                patch.object(outer.subprocess, "run") as launch:
            self.assertRaises(OSError, outer.run, True)
            launch.assert_not_called()
        with patch.object(outer, "run", side_effect=ValueError("private detail")) as run, \
                patch.object(outer.sys, "argv", ["chromium_lab.py", "--native"]), \
                self.assertRaises(SystemExit) as failure:
            outer.main()
        run.assert_called_once_with(True)
        self.assertNotIn("private detail", str(failure.exception))

    def test_only_the_native_session_receives_the_renderer_and_inventory(self):
        native = outer.command(Path("/fixture"), True)
        reference = outer.command(Path("/fixture"))
        for target in ("/tools/renderer.inventory", "/tools/render_sandbox.py",
                       "/tools/isolation.py", "/scene_fixture.py", "/early_fixture.py",
                       "/target/x86_64-unknown-linux-gnu/debug/renderer"):
            self.assertNotIn(target, reference)
            self.assertEqual(native[native.index(target) - 2], "--ro-bind")

    def test_partial_or_misleading_native_evidence_is_rejected(self):
        report = (outer.NATIVE_REPORT + b"rendered=10 cancelled=7 stale=2 recovery=ok "
                  b"tcp=20 https=19 peer_closed=7 max_cancel_us=999999\n"
                  b"early=pending,prewrite http=0 recovery=1 "
                  b"connect_cancel_us=678 prewrite_cancel_us=567\n")
        self.assertEqual(outer.native_report(report), report.decode("ascii"))
        for invalid in (outer.NATIVE_REPORT, report[len(outer.NATIVE_REPORT):],
                        report.replace(b"warnings=3", b"warnings=2"),
                        report.replace(b"https=25", b"https=26"),
                        report.replace(b"peer_closed=7", b"peer_closed=6"),
                        report.replace(b"https=19", b"https=20"),
                        report.replace(b"999999", b"0"), report.replace(b"999999", b"1000000"),
                        report.replace(b"http=0", b"http=1"), report.replace(b"recovery=1", b"recovery=0"),
                        report.replace(b"=678", b"=0"), report.replace(b"=678", b"=80000"), report.replace(b"=567", b"=1000000"),
                        report.split(b"early=")[0], report + b"private\n", report + report, report[:-1]):
            self.assertRaises(ValueError, outer.native_report, invalid)
