"""Offline checks for the native loopback fixture. No sockets or child processes."""

from collections import Counter
import ssl
import subprocess
import time
import unittest
from unittest.mock import MagicMock, Mock, call, patch

import native_fixture as native
import replay

ORACLE = b"".join(replay.reference()[0])
REQUEST = b"GET /native/1 HTTP/1.1\r\nHost: media.test:41000\r\nConnection: close\r\n\r\n"


class NativeFixtureTests(unittest.TestCase):
    def test_require_isolated_network_before_launch(self):
        with patch.object(native.socket, "if_nameindex", return_value=[(1, "lo"), (2, "eth0")]), \
                patch.object(native.subprocess, "Popen") as spawn:
            self.assertRaises(ValueError, native.start, "--cycle", 41000, b"ca")
            spawn.assert_not_called()

    def test_fixed_binary_and_bounded_bootstrap(self):
        with patch.object(native, "guard"), patch.object(native.os, "set_blocking") as blocking, \
                patch.object(native.subprocess, "Popen") as spawn:
            for args in (("--other", 41000, b"ca"), ("--cycle", 443, b"ca"),
                         ("--cycle", 65536, b"ca"), ("--cycle", 41000, b""),
                         ("--cycle", 41000, b"x" * 4097)):
                self.assertRaises(ValueError, native.start, *args)
            spawn.assert_not_called()
            child = spawn.return_value
            child.stdin.fileno.return_value = 5
            child.stdin.write.return_value = 6
            self.assertIs(native.start("--comparison", 41000, b"ca"), child)
            spawn.assert_called_once_with(["/network", "--comparison"], env={}, cwd="/",
                                          close_fds=True, bufsize=0, stdin=subprocess.PIPE,
                                          stdout=subprocess.PIPE, stderr=subprocess.DEVNULL)
            child.stdin.write.assert_called_once_with(b"\xa0\x28\x00\x02ca")
            self.assertEqual(blocking.call_args_list, [call(5, False), call(5, True)])
            child.stdin.write.return_value = 5
            self.assertRaises(ValueError, native.start, "--cycle", 41000, b"ca")
            child.kill.assert_called_once()
            child.__exit__.assert_called_once()

    def test_cycle_is_indexed_by_all_decisions(self):
        events = native.cycle_events(ORACLE)
        self.assertEqual(events[:3], [("media.test", 17), ("media.test", 21), ("tracker.test", 22)])
        self.assertEqual(Counter(host for host, _ in events),
                         {"media.test": 128, "tracker.test": 11, "beacon.test": 41})
        for invalid in [ORACLE[ORACLE.index(b"\n") + 1:], ORACLE.replace(b"Allow 1", b"Allow 0", 1),
                        ORACLE.replace(b"Media 1 Allow", b"Manual 1 Allow", 1)]:
            self.assertRaises(ValueError, native.cycle_events, invalid)

    def test_expected_request_and_response_only(self):
        def send(parts, pending=0):
            stream = Mock()
            stream.recv.side_effect = parts
            stream.pending.return_value = pending
            native.exchange(stream, time.monotonic() + 3, "--boundaries", "media.test", 41000, 1)
            return stream

        stream = send([REQUEST[:16], REQUEST[16:]])
        stream.sendall.assert_called_once_with(
            b"HTTP/1.1 302 Found\r\nLocation: https://tracker.test:41000/native/1\r\n"
            b"Content-Length: 0\r\nConnection: close\r\n\r\n")
        for request in [REQUEST.replace(b"media", b"manual"), REQUEST.replace(b"/1 ", b"/2 "),
                        REQUEST + b"x", b""]:
            self.assertRaises(ValueError, send, [request])
        self.assertRaises(ValueError, send, [REQUEST], 1)
        self.assertRaises(TimeoutError, native.remaining, time.monotonic() - 1)

    def test_certificate_failure_requires_the_exact_sni(self):
        def attempt(mode, names, error, version="TLSv1.3"):
            context = MagicMock()
            stream = context.wrap_socket.return_value.__enter__.return_value
            stream.version.return_value = version

            def handshake():
                for name in names:
                    context.sni_callback(stream, name, context)
                if error:
                    raise ssl.SSLError("Certificate refused")

            stream.do_handshake.side_effect = handshake
            native.receive(MagicMock(), context, mode, ("media.test", 1), time.monotonic() + 3)

        with patch.object(native, "exchange") as exchange:
            good = ["media.test"]
            attempt("--bad-certificate", good, True)
            self.assertRaises(ValueError, attempt, "--bad-certificate", good, False)
            for names in [[], ["tracker.test"], good * 2]:
                self.assertRaises(ValueError, attempt, "--bad-certificate", names, True)
                self.assertRaises(ValueError, attempt, "--cycle", names, False)
            self.assertRaises(ValueError, attempt, "--cycle", good, True)
            self.assertRaises(ValueError, attempt, "--cycle", good, False, "TLSv1.2")
            exchange.assert_not_called()
            attempt("--cycle", good, False)
            exchange.assert_called_once()

    def test_trace_and_raw_connections_must_agree(self):
        def session(raw_count=1, output=b"ok", pending=False, exit_code=0):
            with patch.object(native, "guard"), patch.object(native.socket, "socket") as socket, \
                    patch.object(native, "start") as start, patch.object(native, "receive"), \
                    patch.object(native.select, "select") as select:
                listener = socket.return_value.__enter__.return_value
                child = start.return_value.__enter__.return_value
                child.stdout.read.side_effect = [output, b""]
                child.wait.return_value = exit_code
                ready = [[listener]] * raw_count + [[child.stdout], [child.stdout],
                                                     [listener] if pending else []]
                select.side_effect = [(items, [], []) for items in ready]
                native.check_session("--cycle", Mock(), b"ca", [("media.test", 17)], b"ok")
                listener.bind.assert_called_once_with(("127.0.0.1", 0))

        session()
        for case in [dict(raw_count=0), dict(raw_count=2), dict(output=b"o"),
                     dict(output=b"other"), dict(pending=True), dict(exit_code=1)]:
            self.assertRaises(ValueError, session, **case)

    def test_bad_phase_and_eof_must_not_open_a_connection(self):
        for phase in (b"", b"\x02"):
            with patch.object(native, "session") as session, patch.object(native.select, "select") as select:
                listener, child = MagicMock(), MagicMock()
                session.return_value.__enter__.return_value = listener, child
                child.stdin.write.return_value = 1
                child.wait.return_value = 1
                child.stdout.read.return_value = b""
                select.return_value = ([child.stdout], [], [])
                native.check_refusal(b"ca", phase)
                session.assert_called_once_with("--comparison", b"ca")
                listener.accept.assert_not_called()
                child.stdin.close.assert_called_once()
                if phase:
                    child.stdin.write.assert_called_once_with(phase)
                else:
                    child.stdin.write.assert_not_called()

    def test_stalled_peer_requires_bounded_failure_without_output(self):
        def stall(delay=2, header=b"\x16", status=1, output=b"", scheduling=0):
            clock = 0

            def poll(ready, *_):
                nonlocal clock
                if ready == [listener]:
                    clock += scheduling
                return ready, [], []

            def wait(timeout):
                nonlocal clock
                clock += delay
                return status

            with patch.object(native, "session") as session, patch.object(native.select, "select") as select, \
                    patch.object(native.time, "monotonic", side_effect=lambda: clock):
                listener, child = MagicMock(), MagicMock()
                session.return_value.__enter__.return_value = listener, child
                peer = listener.accept.return_value[0].__enter__.return_value
                peer.recv.return_value = header
                child.stdin.write.return_value = 1
                child.wait.side_effect = wait
                child.stdout.read.return_value = output
                select.side_effect = poll
                native.check_refusal(b"ca", b"\x01")
                listener.accept.assert_called_once()
                peer.sendall.assert_not_called()
                child.wait.assert_called_once_with(timeout=5 - scheduling)

        stall()
        stall(delay=1.4, scheduling=0.6)
        for case in (dict(delay=1), dict(delay=6), dict(header=b""), dict(status=0), dict(output=b"1")):
            self.assertRaises(ValueError, stall, **case)

    def test_two_distinct_negative_controls(self):
        trust = Mock(side_effect=[("good", b"first"), ("wrong-name", b"second")])
        with patch.object(native, "guard"), patch.object(native, "check_session") as check, \
                patch.object(native, "check_refusal") as refuse, patch("builtins.print") as report:
            native.run(trust, ORACLE)
            self.assertEqual(trust.call_args_list, [call(), call(negative=True)])
            self.assertEqual(refuse.call_args_list, [call(b"first", value) for value in (b"\x02", b"", b"\x01")])
            self.assertEqual([entry.args[:3] for entry in check.call_args_list],
                             [("--cycle", "good", b"first"), ("--boundaries", "good", b"first"),
                              ("--controls", "good", b"first"),
                              ("--bad-certificate", "wrong-name", b"second"),
                              ("--bad-certificate", "good", b"second")])
            self.assertEqual([entry.args[4] for entry in check.call_args_list[-2:]],
                             [b"certificate=wrong-name\n", b"certificate=bad-signature\n"])
            controls = check.call_args_list[2].args[3]
            self.assertEqual(len(controls), 25)
            self.assertEqual([seq for host, seq in controls if host == "beacon.test"], [5, 6, 8, 11])
            self.assertFalse(any(seq in (18, 19, 20) for _, seq in controls))
            self.assertEqual(report.call_args_list, [
                call("native=528 tcp=180 https=180 withheld=348 boundary_exchanges=11 rejected_certificates=2"),
                call("controls=21 https=25 warnings=3")])
