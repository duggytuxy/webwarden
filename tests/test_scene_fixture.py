"""Offline receiver tests with scripted peers, pipes and deadlines."""

import ssl
import unittest
from unittest.mock import MagicMock, Mock, call, patch

import scene_fixture as scene

MEDIA, TRACKER = "media.test", "tracker.test"
TRACE = b"rendered=10 cancelled=7 stale=2 recovery=ok\n"
HELLO = b"\x16\x03\x01\x00\x05\x01\x00\x00\x01x"
SUCCESS = b"HTTP/1.1 204 No Content\r\nConnection: close\r\n\r\n"


class SceneFixtureTests(unittest.TestCase):
    def setUp(self):
        self.clock = 0
        self.events = []
        self.accepts = []
        self.child, self.listener, self.context = Mock(), Mock(), Mock()
        self.listener.getsockname.return_value = ("127.0.0.1", 41000)
        self.listener.accept.side_effect = lambda: self.accepts.pop(0)
        self.child.wait.return_value = 0
        self.child.stdout.read.side_effect = [TRACE[:5], TRACE[5:], b""]
        self.child.stdin.write.side_effect = self.signal
        self.previous = self.context.sni_callback
        self.context.wrap_socket.side_effect = self.wrap
        self.context.wrap_bio.side_effect = self.hello
        self.enterContext(patch.object(scene.time, "monotonic", side_effect=lambda: self.clock))
        self.poll = self.enterContext(patch.object(scene.select, "select", side_effect=self.ready))
        self.receiver = scene.Receiver(self.listener, self.child, self.context)

    def ready(self, readers, _, __, timeout):
        return ([readers[-1]] if timeout else [], [], [])

    def signal(self, frame):
        self.events.append(("signal", frame[0]))
        return len(frame)

    def wrap(self, raw, *, server_side, suppress_ragged_eofs):
        self.assertTrue(server_side)
        self.assertFalse(suppress_ragged_eofs)
        for name in raw.names:
            self.context.sni_callback(raw.peer, name, self.context)
        return raw.peer

    def hello(self, incoming, outgoing, *, server_side):
        self.assertTrue(server_side)

        def handshake():
            self.assertEqual(incoming.read(), HELLO)
            self.context.sni_callback(None, MEDIA, self.context)
            outgoing.write(b"withheld")
            raise ssl.SSLWantReadError

        return Mock(do_handshake=Mock(side_effect=handshake))

    def queue(self, seq, host=MEDIA):
        raw = MagicMock()
        raw.names = [host]
        self.accepts.append((raw, ("127.0.0.1", 42000)))
        peer = raw if seq == 8 else raw.peer
        peer.__enter__.return_value = peer
        peer.version.return_value = "TLSv1.3"
        peer.pending.return_value = 0
        request = (f"GET /native/{seq} HTTP/1.1\r\nHost: {host}:41000\r\n"
                   "Connection: close\r\n\r\n").encode("ascii")
        chunks = [HELLO[:5], HELLO[5:]] if seq == 8 else [request[:8], request[8:]]

        def recv(count):
            if chunks:
                data = chunks.pop(0)
                self.assertLessEqual(len(data), count)
                return data
            self.clock += 0.125
            self.events.append(("close", seq))
            return b""

        peer.recv.side_effect = recv
        peer.sendall.side_effect = lambda data: self.events.append(("reply", seq))
        return peer

    def test_exact_dispatches_and_cancellations(self):
        schedule = [(1, MEDIA), (2, MEDIA), (2, MEDIA), (3, MEDIA), (3, TRACKER)]
        schedule += [(seq, MEDIA) for seq in range(4, 17)] + [(16, TRACKER), (17, MEDIA)]
        peers = [self.queue(*event) for event in schedule]
        with patch.object(scene.native, "guard") as guard, patch.object(scene.native, "session") as session, \
                patch.object(scene.os, "set_blocking") as blocking, patch("builtins.print") as report:
            session.return_value.__enter__.return_value = self.listener, self.child
            scene.run(self.context, b"ca")
            guard.assert_called_once()
            session.assert_called_once_with("--render", b"ca")
            blocking.assert_called_once_with(self.child.stdin.fileno(), False)
            report.assert_called_once_with("rendered=10 cancelled=7 stale=2 recovery=ok "
                                           "tcp=20 https=19 peer_closed=7 max_cancel_us=250000")
        self.assertFalse(self.accepts)
        self.assertIs(self.context.sni_callback, self.previous)
        self.child.stdin.close.assert_called_once()
        self.assertEqual(self.child.stdin.write.call_args_list,
                         [call(bytes([seq])) for seq in (5, 6, 7, 8, 9, 11, 12, 14, 16)])
        self.assertEqual(self.events[12:19], [("signal", 5), ("signal", 6), ("signal", 7),
                                             ("close", 5), ("close", 6), ("reply", 7), ("close", 7)])
        for index, ((seq, host), peer) in enumerate(zip(schedule, peers)):
            if index == 1:
                peer.sendall.assert_called_once_with(
                    b"HTTP/1.1 302 Found\r\nLocation: https://media.test:41000/native/2\r\n"
                    b"Content-Length: 0\r\nConnection: close\r\n\r\n")
            elif seq == 12:
                peer.sendall.assert_called_once_with(SUCCESS[:-2])
            elif seq in (5, 6, 8, 9, 14) or (seq, host) == (16, TRACKER):
                peer.sendall.assert_not_called()
            else:
                peer.sendall.assert_called_once_with(SUCCESS)

    def test_guard_runs_before_session(self):
        with patch.object(scene.native, "sys") as system, patch.object(scene.native, "session") as session:
            system.flags.isolated = 0
            self.assertRaises(ValueError, scene.run, self.context, b"ca")
            session.assert_not_called()

    def test_wrong_identity_tls_or_request_never_gets_a_reply(self):
        for names in ([], [TRACKER], [MEDIA, MEDIA]):
            peer = self.queue(1)
            self.accepts[0][0].names = names
            self.assertRaises(ValueError, self.receiver.deliver, 1)
            peer.sendall.assert_not_called()
            self.assertIs(self.context.sni_callback, self.previous)
        self.queue(1).version.return_value = "TLSv1.2"
        self.assertRaises(ValueError, self.receiver.deliver, 1)
        self.queue(1).pending.return_value = 1
        self.assertRaises(ValueError, self.receiver.deliver, 1)
        self.queue(2)
        self.assertRaises(ValueError, self.receiver.deliver, 1)
        self.queue(1).recv.side_effect = [b"GET ", b""]
        self.assertRaises(ValueError, self.receiver.deliver, 1)

    def test_only_one_complete_client_hello_is_held(self):
        for chunks in ([b""], [HELLO[:3] + b"\xff\xff"], [HELLO[:5], b"\x02" + HELLO[6:]],
                       [HELLO[:5], HELLO[5:-1], b""], [HELLO[:5], HELLO[5:], b"x"]):
            peer = self.queue(8)
            peer.recv.side_effect = chunks
            self.assertRaises(ValueError, self.receiver.cancel, 8)
            peer.sendall.assert_not_called()
        self.assertEqual(self.receiver.closed, 0)
        self.context.wrap_bio.side_effect = None
        self.queue(8)
        self.assertRaises(ValueError, self.receiver.cancel, 8)

    def test_dead_already_extra_connection_or_failed_signal(self):
        peer = Mock()
        for ready in ([peer], [self.listener]):
            self.poll.side_effect = None
            self.poll.return_value = ready, [], []
            self.assertRaises(ValueError, self.receiver.signal, 9, peer)
        self.child.stdin.write.assert_not_called()
        self.poll.return_value = [], [], []
        self.child.stdin.write.side_effect = None
        self.child.stdin.write.return_value = None
        self.assertRaises(ValueError, self.receiver.signal, 9, peer)

    def test_shutdown_must_be_timely_and_cannot_contain_another_request(self):
        peer = Mock()
        peer.recv.side_effect = ConnectionResetError
        scene.expect_close(peer, 1)
        for error in (TimeoutError, ssl.SSLError):
            peer.recv.side_effect = error
            self.assertRaises(error, scene.expect_close, peer, 1)
        peer.recv.side_effect = [b"G"]
        self.assertRaises(ValueError, scene.expect_close, peer, 1)

        def late(count):
            self.clock += 0.625
            return b""

        peer.recv.side_effect = late
        self.assertRaises(TimeoutError, self.receiver.cancelled, 0, 0, peer, peer)
        self.assertEqual(peer.settimeout.call_args_list[-2:], [call(1), call(0.375)])
        self.assertRaises(TimeoutError, self.receiver.cancelled, 0, self.clock, peer)
        self.assertEqual(self.receiver.max_cancel_us, 0)

    def test_tls_shutdown_still_requires_tcp_eof_or_reset(self):
        peer = Mock(spec=ssl.SSLSocket)
        peer.pending.return_value = 0
        peer.fileno.return_value = 6
        for result in (b"", BrokenPipeError, ssl.SSLEOFError):
            with self.subTest(result=result), patch.object(scene.socket, "fromfd") as duplicate:
                peer.recv.side_effect = [result] * 5
                peer.pending.return_value = 0
                raw = duplicate.return_value.__enter__.return_value
                raw.recv.side_effect = [b"", ConnectionResetError, b"x", TimeoutError]
                scene.expect_close(peer, 1)
                duplicate.assert_called_once_with(6, scene.socket.AF_INET, scene.socket.SOCK_STREAM)
                raw.settimeout.assert_called_once_with(1)
                scene.expect_close(peer, 1)
                self.assertRaises(ValueError, scene.expect_close, peer, 1)
                self.assertRaises(TimeoutError, scene.expect_close, peer, 1)
                peer.pending.return_value = 1
                self.assertRaises(ValueError, scene.expect_close, peer, 1)
                self.assertEqual(duplicate.return_value.__exit__.call_count, 4)

    def test_exact_output_exit_and_no_trailing_accepts(self):
        self.receiver.tcp, self.receiver.https, self.receiver.closed = 20, 19, 7
        for trace, code in ((TRACE[:-1], 0), (TRACE + b"x", 0), (b"", 0), (TRACE, 1)):
            self.child.stdout.read.side_effect = [trace, b""]
            self.child.wait.return_value = code
            self.assertRaises(ValueError, self.receiver.finish)
        self.poll.side_effect = None
        for ready in ([], [self.listener], [self.child.stdout, self.listener]):
            self.poll.return_value = ready, [], []
            self.assertRaises(ValueError, self.receiver.finish)
