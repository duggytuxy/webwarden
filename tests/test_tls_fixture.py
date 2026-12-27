"""Verify peer evidence and refusal paths using only anonymous socket pairs."""

from contextlib import redirect_stdout
from datetime import datetime, timezone
from hashlib import sha256
import importlib.util
from io import StringIO
import json
import os
from pathlib import Path
import socket
import ssl
import subprocess
import sys
import unittest
from unittest.mock import Mock, patch


SCRIPT = Path(__file__).resolve().parents[1] / "ui/tls_fixture.py"
SPEC = importlib.util.spec_from_file_location("tls_fixture", SCRIPT)
fixture = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(fixture)
EXPECTED = {"journal.example", "mail.example", "agenda.example", "studio.example",
            "notes.example", "review.example", "malware.example", "transfer.example"}


class TlsFixtureTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.issued = {}
        cls.anonymous = []
        issue = fixture._issue

        def capture(name, cert, key, *args):
            issue(name, cert, key, *args)
            for file in (cert, key):
                info = os.fstat(file.fileno())
                cls.anonymous.append((info.st_nlink, info.st_mode & 0o077))
            pem = Path(f"/proc/self/fd/{cert.fileno()}").read_text(encoding="ascii")
            cls.issued[name] = sha256(ssl.PEM_cert_to_DER_cert(pem)).hexdigest()

        with patch.object(fixture, "_issue", capture):
            cls.client, cls.servers = fixture.contexts()

    def test_local_peers_match_independent_leaf_fingerprints(self):
        self.assertEqual(self.anonymous, [(0, 0)] * 18)
        self.assertEqual(self.client.cert_store_stats()["x509_ca"], 1)
        self.assertTrue(self.client.verify_flags & ssl.VERIFY_X509_STRICT)
        self.assertFalse(self.client.hostname_checks_common_name)
        self.assertEqual(set(self.servers), EXPECTED)
        with patch.object(socket, "getaddrinfo", side_effect=AssertionError), \
                patch.object(socket.socket, "connect", side_effect=AssertionError), \
                patch.object(socket.socket, "bind", side_effect=AssertionError), \
                patch.object(socket, "socketpair", wraps=socket.socketpair) as pairs:
            for host, server in self.servers.items():
                result = fixture.probe(host, self.client, server)
                self.assertEqual(result["sha256"], self.issued[host])
            self.assertEqual(pairs.call_count, 8)
            for call in pairs.call_args_list:
                self.assertEqual(call.args, (socket.AF_UNIX,))

    def test_trust_and_hostname_are_independently_required(self):
        server = self.servers["journal.example"]
        untrusted = fixture._context(ssl.PROTOCOL_TLS_CLIENT)
        self.assertEqual(untrusted.cert_store_stats()["x509_ca"], 0)
        self.assertRaises(ssl.SSLCertVerificationError, fixture.probe,
                          "journal.example", untrusted, server)
        self.assertRaises(ssl.SSLCertVerificationError, fixture.probe,
                          "mail.example", self.client, server)
        self.assertEqual(fixture.probe("journal.example", self.client, server)["protocol"], "TLSv1.3")

    def test_probe_rejects_unknown_names_or_disabled_hostname_checks_before_io(self):
        server = self.servers["journal.example"]
        unchecked = fixture._context(ssl.PROTOCOL_TLS_CLIENT)
        unchecked.check_hostname = False
        with patch.object(socket, "socketpair") as pairs:
            self.assertRaises(ValueError, fixture.probe, "sub.journal.example", self.client, server)
            self.assertRaises(ValueError, fixture.probe, "journal.example", unchecked, server)
            pairs.assert_not_called()

    def test_cli_returns_one_fresh_bounded_record_per_exact_host(self):
        run = subprocess.run([sys.executable, "-I", SCRIPT], check=True, timeout=5,
                             env={}, cwd="/", stdin=subprocess.DEVNULL, capture_output=True)
        self.assertEqual(run.stderr, b"")
        self.assertLess(len(run.stdout), 4096)
        self.assertEqual(run.stdout.count(b"\n"), 1)
        result = json.loads(run.stdout)
        self.assertEqual(set(result), EXPECTED)
        self.assertEqual(len({record["sha256"] for record in result.values()}), 8)
        now = datetime.now(timezone.utc)
        for host, record in result.items():
            self.assertEqual(set(record), {"subject", "issuer", "protocol", "valid_from",
                                          "valid_to", "sha256"})
            self.assertEqual(record["subject"], host)
            self.assertEqual(record["issuer"], "WEBwarden Lab CA")
            self.assertEqual(record["protocol"], "TLSv1.3")
            self.assertRegex(record["sha256"], r"^[0-9a-f]{64}$")
            self.assertNotEqual(record["sha256"], self.issued[host])
            start = datetime.fromisoformat(record["valid_from"])
            end = datetime.fromisoformat(record["valid_to"])
            self.assertLessEqual(start, now)
            self.assertLess(now, end)
            self.assertEqual((end - start).total_seconds(), 86400)

    def test_failed_or_partial_evidence_is_never_printed(self):
        for args in [[], ["journal.example"]]:
            output = StringIO()
            with patch.object(sys, "argv", [str(SCRIPT), *args]), redirect_stdout(output), \
                    patch.object(fixture, "contexts", return_value=(self.client, self.servers)), \
                    patch.object(fixture, "probe", side_effect=[{}] * 7 + [ssl.SSLError("detail")]) as probe:
                self.assertRaisesRegex(SystemExit, "^Local TLS evidence unavailable$", fixture.main)
                self.assertEqual(probe.call_count, 0 if args else 8)
            self.assertEqual(output.getvalue(), "")

    def test_stalled_handshake_and_expired_generation_budget_stop(self):
        left, right = Mock(), Mock()
        left.do_handshake.side_effect = ssl.SSLWantReadError
        right.do_handshake.side_effect = ssl.SSLWantWriteError
        self.assertRaises(TimeoutError, fixture._handshake, left, right)
        self.assertEqual(left.do_handshake.call_count, 16)
        self.assertEqual(right.do_handshake.call_count, 16)
        with patch.object(subprocess, "run") as run:
            self.assertRaises(TimeoutError, fixture._issue, fixture.ISSUER, None, None, 0)
            run.assert_not_called()
