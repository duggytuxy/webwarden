"""Regression checks for the native window evidence reader."""

from io import BytesIO
from unittest import TestCase

import connected_replay as replay


class ConnectedWindowTests(TestCase):
    def test_only_the_requested_scopes_can_enable_optional_requests(self):
        for seq, (_, site, choice) in enumerate(replay.cases(), 1):
            prefix, received = replay.expected(seq, site, choice)
            self.assertEqual(received, 0 if site not in range(5) else 3 if choice == 0 else 1)
            self.assertTrue(prefix.startswith(f"WW3 {received} ".encode("ascii")))
            self.assertNotIn(b"X", prefix.split(b"#")[1])

    def test_only_canonical_exact_scenes(self):
        full = bytes.fromhex("f0ff") * 147
        self.assertEqual(replay.unpack(full + bytes.fromhex("f0b3")), b"A" * 35000)
        for tail in ("f0", "f01f", "f0b2", "f0b4", "20f0b2", "f0b320", "1f"):
            with self.assertRaises(ValueError):
                replay.unpack(full + bytes.fromhex(tail))

    def test_reject_oversized_replayed_and_unexpected_frames(self):
        home = replay.expected(1, -1, None)[0] + b"\n"
        page = replay.expected(2, 0, None)[0] + bytes.fromhex("f0ff") * 147 + bytes.fromhex("f0b3") + b"\n"
        for data in (home + home, page, home[:-1] + b"A\n", home + page[:-2] + b"\n",
                     home + page[:-1] + b"A\n", home + page.replace(bytes.fromhex("f0b3"), b"Q"),
                     home + b"A" * 4097):
            stream = BytesIO(data + b"extra\n")
            with self.assertRaises(ValueError):
                replay.verify(stream)
            self.assertGreaterEqual(len(stream.read()), 6)
