"""Offline checks for the decision oracle and the HTTPS receipt comparator."""

from collections import Counter
import os
import time
import unittest
from unittest.mock import Mock, patch

import replay


class ReplayTests(unittest.TestCase):
    def setUp(self):
        self.rows, self.receipts = replay.reference()

    def test_exact_workload(self):
        self.assertEqual(len(self.rows), 528)
        self.assertEqual(Counter(row.split()[4] for row in self.rows), {
            b"Hold": 16, b"BlockManual": 128, b"Allow": 160,
            b"BlockTracker": 204, b"Paused": 20,
        })
        dispatched = list(replay.dispatches(b"".join(self.rows), self.rows, 0))
        self.assertEqual(dispatched, self.receipts)
        self.assertEqual(Counter(site for site, _, _ in dispatched),
                         {"studio": 64, "journal": 64, "tracker": 11, "beacon": 41})

    def test_reject_unexpected_tracker_and_missing_allowed_segment(self):
        self.assertEqual(self.rows[17], b"1 1 Tracker 1 BlockTracker 0\n")
        self.assertEqual(self.receipts[0], ("journal", 17, 1))
        leak = self.receipts[:1] + [("tracker", 18, 1)] + self.receipts[1:]
        for observed in (leak, self.receipts[1:]):
            with self.assertRaises(ValueError):
                replay.verify_receipts(self.receipts, observed)

    def test_reject_wrong_server_revision_order_and_duplicates(self):
        for observed in ([("studio", 17, 1)] + self.receipts[1:],
                         [("journal", 17, 2)] + self.receipts[1:],
                         self.receipts[:2][::-1] + self.receipts[2:],
                         self.receipts[:1] + self.receipts):
            with self.assertRaises(ValueError):
                replay.verify_receipts(self.receipts, observed)

    def test_receiving_address_identifies_the_endpoint(self):
        pairs = {}
        for site, address in replay.HOSTS.items():
            receiver = Mock()
            receiver.getsockname.return_value = (address, 55000)
            pairs[site] = (Mock(), receiver)
        registry = replay.register(pairs)
        pairs["journal"], pairs["studio"] = pairs["studio"], pairs["journal"]
        with self.assertRaises(ValueError):
            replay.register(pairs)
        sender, receiver = pairs["journal"]
        sender.getpeername.return_value = receiver.getsockname()
        sender.recv.return_value = replay.RESPONSE
        receiver.recv.side_effect = [b"GET /017/01 HTTP/1.1\r\n", b"Host: 127.0.0.2:55000\r\n\r\n"]
        self.assertEqual(replay.exchange(pairs["journal"], 17, 1, registry), ("studio", 17, 1))

    def test_reject_corrupt_or_unexpected_trace_before_dispatch(self):
        trace = b"".join(self.rows)
        for data in (trace[:-1], trace + b"\n", trace.replace(b"Hold 0", b"Hold 1", 1),
                     trace.replace(b"Tracker 1 BlockTracker 0", b"Tracker 1 Allow 1", 1),
                     trace.replace(b"Media 1 Allow", b"Media 2 Allow", 1)):
            with self.assertRaises(ValueError):
                next(replay.dispatches(data, self.rows, 0))

    def test_timeout_and_short_frame_fail_closed(self):
        read_fd, write_fd = os.pipe()
        with os.fdopen(read_fd, "rb") as stream:
            os.close(write_fd)
            for deadline in (time.monotonic() - 1, time.monotonic() + 1):
                with self.assertRaises(ValueError):
                    replay.read_frame(stream, 1, deadline)

    def test_private_failure_output(self):
        with patch.object(replay, "contexts", side_effect=OSError("sensitive path")), \
                patch.object(replay.sys, "argv", ["replay.py"]), \
                self.assertRaises(SystemExit) as result:
            replay.main()
        self.assertEqual(str(result.exception), "Local HTTPS replay failed")
