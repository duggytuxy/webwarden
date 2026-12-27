"""Offline checks for early cancellation with a scripted kernel, peers and child."""

import unittest
from unittest.mock import MagicMock, Mock, call, mock_open, patch

import early_fixture as early

HEADER = "sl local_address rem_address st tx_queue rx_queue tr tm->when retrnsmt uid timeout inode\n"
LISTENER = "0: 0100007F:A028 00000000:0000 0A 0 0 0 1 0 1\n"
GUARD = "1: 0100007F:A410 0100007F:A028 01 0 0 0 1 0 2\n"
PENDING = "2: 0100007F:A411 0100007F:A028 02 0 0 0 1 0 3\n"
REVERSE = "3: 0100007F:A028 0100007F:A410 01 0 0 0 1 0 4\n"
BASE = HEADER + LISTENER + GUARD + REVERSE


class EarlyFixtureTests(unittest.TestCase):
    def test_require_exact_loopback_control_and_unique_syn_sent(self):
        def observe(data):
            with patch("builtins.open", mock_open(read_data=data)) as table:
                result = early.pending(41000, 42000)
                table.assert_called_once_with("/proc/net/tcp", encoding="ascii")
                return result

        self.assertFalse(observe(BASE + PENDING.replace("A028", "A029")))
        self.assertTrue(observe(BASE + PENDING))
        for bad in (HEADER + GUARD, HEADER + LISTENER, BASE + GUARD, BASE + PENDING * 2,
                    BASE.replace(REVERSE, ""), BASE + REVERSE, BASE + REVERSE.replace("A410", "A412"),
                    BASE.replace("00000000:0000", "0100007F:0000"), BASE + PENDING.replace(" 02 ", " 01 "),
                    BASE + PENDING.replace("0100007F:A411", "0200007F:A411"),
                    BASE + "bad\n", BASE[:-1], BASE + "x" * 262144 + "\n"):
            self.assertRaises(ValueError, observe, bad)
        for port in ("A028", "A410", "A41", "A41Z", "0000"):
            self.assertRaises(ValueError, observe, BASE + PENDING.replace("A411", port))

    def setUp(self):
        self.now = 0
        self.listener, self.child, self.context = Mock(), Mock(), Mock()
        self.listener.getsockname.return_value = ("127.0.0.1", 41000)
        self.child.wait.return_value = 0
        self.child.stdin.write.return_value = 1
        self.child.stdout.read.side_effect = self.read
        self.markers = list(b"CWDOK\n")
        self.previous = self.context.sni_callback
        self.names = ["media.test"]
        self.context.wrap_socket.side_effect = self.wrap
        self.raw = MagicMock()
        self.peer = self.raw.peer
        self.peer.__enter__.return_value = self.peer
        self.peer.version.return_value = "TLSv1.3"
        self.peer.pending.return_value = 0
        self.peer.recv.return_value = b""
        recovery = MagicMock()
        self.reply = recovery.peer
        self.reply.__enter__.return_value = self.reply
        self.reply.version.return_value = "TLSv1.3"
        self.reply.pending.return_value = 0
        self.reply.recv.side_effect = [
            b"GET /native/3 HTTP/1.1\r\nHost: media.test:41000\r\nConnection: close\r\n\r\n", b""]
        self.accepts = [(MagicMock(), ("127.0.0.1", 42000)), (self.raw, ("127.0.0.1", 42001)),
                        (recovery, ("127.0.0.1", 42002))]
        self.listener.accept.side_effect = lambda: self.accepts.pop(0)
        self.enterContext(patch.object(early.time, "monotonic", side_effect=lambda: self.now))
        self.poll = self.enterContext(patch.object(early.select, "select", side_effect=self.ready))
        self.guard = self.enterContext(patch.object(early.native, "guard"))
        self.session = self.enterContext(patch.object(early.native, "session"))
        self.session.return_value.__enter__.return_value = self.listener, self.child
        self.blocking = self.enterContext(patch.object(early.os, "set_blocking"))
        self.report = self.enterContext(patch("builtins.print"))
        socket = self.enterContext(patch.object(early.socket, "socket"))
        self.control = socket.return_value.__enter__.return_value
        self.control.getsockname.return_value = ("127.0.0.1", 42000)

    def wrap(self, raw, *, server_side, suppress_ragged_eofs):
        self.assertTrue(server_side)
        self.assertFalse(suppress_ragged_eofs)
        for name in self.names:
            self.context.sni_callback(raw.peer, name, self.context)
        return raw.peer

    def read(self, size):
        self.assertEqual(size, 1)
        self.now += 0.015625
        return bytes([self.markers.pop(0)]) if self.markers else b""

    def ready(self, readers, _, __, timeout):
        return (readers[:1] if timeout else [], [], [])

    def exercise(self, states=(False, True, False)):
        with patch.object(early, "pending", side_effect=states):
            early.run(self.context, b"ca")

    def test_ordered_signals_and_join_times(self):
        self.exercise()
        self.guard.assert_called_once()
        self.session.assert_called_once_with("--early", b"ca")
        self.blocking.assert_called_once_with(self.child.stdin.fileno(), False)
        self.control.connect.assert_called_once_with(("127.0.0.1", 41000))
        self.assertEqual(self.listener.listen.call_args_list, [call(0), call(4)])
        self.assertEqual(self.child.stdin.write.call_args_list,
                         [call(b"S"), call(b"1"), call(b"T"), call(b"2"), call(b"R")])
        self.child.stdin.close.assert_called_once()
        self.assertIs(self.context.sni_callback, self.previous)
        self.peer.recv.assert_called_once_with(1)
        self.peer.sendall.assert_not_called()
        self.reply.sendall.assert_called_once_with(early.native.SUCCESS)
        self.report.assert_called_once_with("early=pending,prewrite http=0 recovery=1 "
                                            "connect_cancel_us=15625 prewrite_cancel_us=15625")

    def test_missing_or_stale_connect(self):
        self.assertRaises(ValueError, self.exercise, [True])
        self.assertRaises(ValueError, self.exercise, [False, True, True])
        with patch.object(early.time, "sleep", side_effect=lambda _: setattr(self, "now", 2)):
            self.assertRaises(TimeoutError, self.exercise, [False, False, False])
        self.listener.accept.assert_not_called()

    def test_connect_timeout_cannot_count_as_cancellation(self):
        def slow_read(size):
            self.now += 0.1
            return self.read(size)

        self.child.stdout.read.side_effect = slow_read
        self.assertRaises(TimeoutError, self.exercise)
        self.listener.accept.assert_not_called()
        self.report.assert_not_called()

    def test_extra_accept_after_guard(self):
        def extra_accept(readers, *args):
            if len(readers) == 2:
                return [self.listener], [], []
            return self.ready(readers, *args)

        self.poll.side_effect = extra_accept
        self.assertRaises(ValueError, self.exercise)
        self.listener.accept.assert_called_once()
        self.assertEqual(self.child.stdin.write.call_args_list, [call(b"S"), call(b"1")])
        self.reply.sendall.assert_not_called()

    def test_preclosed_peer_prevents_second_cancellation(self):
        def closed(readers, *args):
            if self.peer in readers:
                return [self.peer], [], []
            return self.ready(readers, *args)

        self.poll.side_effect = closed
        self.assertRaises(ValueError, self.exercise)
        self.assertEqual(self.child.stdin.write.call_args_list, [call(b"S"), call(b"1"), call(b"T")])
        self.assertIs(self.context.sni_callback, self.previous)

    def test_wrong_identity_tls_or_application_byte(self):
        self.listener.accept.side_effect = None
        self.listener.accept.return_value = self.accepts[1]
        cases = [([], "TLSv1.3", 0, b""), (["tracker.test"], "TLSv1.3", 0, b""),
                 (["media.test"], "TLSv1.2", 0, b""), (["media.test"], "TLSv1.3", 1, b""),
                 (["media.test"], "TLSv1.3", 0, b"G")]
        for names, version, pending, data in cases:
            self.names = names
            self.markers = list(b"WD")
            self.peer.version.return_value = version
            self.peer.pending.return_value = pending
            self.peer.recv.return_value = data
            self.assertRaises(ValueError, early.prewrite, self.listener, self.child, self.context)
            self.assertIs(self.context.sni_callback, self.previous)
        self.peer.sendall.assert_not_called()

    def test_unexpected_or_late_marker(self):
        for marker in (b"", b"D"):
            self.child.stdout.read.side_effect = [marker]
            self.assertRaises(ValueError, early.cancel, self.child, b"1", b"C", 2)
        self.child.stdout.read.side_effect = None
        self.child.stdout.read.return_value = b"C"
        self.assertRaises(ValueError, early.cancel, self.child, b"1", b"C", 2)
        self.child.stdout.read.side_effect = self.read
        self.assertRaises(TimeoutError, early.cancel, self.child, b"1", b"C", 0.01)

    def test_trailing_output_fails_after_recovery(self):
        self.markers.append(1)
        self.assertRaises(ValueError, self.exercise)
        self.reply.sendall.assert_called_once_with(early.native.SUCCESS)
        self.report.assert_not_called()
