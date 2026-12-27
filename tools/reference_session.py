"""Private headless Chromium session. Only launched by chromium_lab.py."""

from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import json
import os
from pathlib import Path
import select
import socket
import ssl
import subprocess
import sys
import tempfile
import threading
import time

sys.path.insert(0, str(Path(__file__).resolve().parent))
import native_fixture

CHROME = "/usr/lib64/chromium-browser/chromium-browser"
EXTENSION = "cabfdgebfbmllpfkbnjebfggmgidngkp"
BASE = f"chrome-extension://{EXTENSION}/"


HOSTS = ("journal.test", "studio.test", "media.test", "tracker.test", "beacon.test", "manual.test")


def check(ok, reason):
    if not ok:
        raise ValueError(reason)


def guard():
    check(sys.flags.isolated and Path(__file__) == Path("/session.py") and sys.argv[1:] in ([], ["--native"])
          and os.getuid() != 0 and os.environ.get("HOME") == "/tmp/home"
          and Path.cwd() == Path("/tmp") and not Path("/tmp/profile").exists()
          and not any(Path("/tmp/home").iterdir()) and socket.if_nameindex() == [(1, "lo")]
          and (sys.argv[1:] == ["--native"]
               or Path(f"/usr/share/chromium/extensions/{EXTENSION}.json").is_file()),
          "Private session required")


class Browser:
    def __init__(self):
        guard()
        self.events = []
        mapping = ", ".join("MAP " + host + " 127.0.0.1" for host in HOSTS + ("invalid.test",))
        args = [CHROME, "--headless=new", "--disable-gpu", "--no-first-run",
                "--no-default-browser-check", "--disable-background-networking",
                "--disable-component-update", "--disable-sync", "--disable-crash-reporter",
                "--no-proxy-server", "--remote-debugging-pipe", "--user-data-dir=/tmp/profile",
                "--host-resolver-rules=" + mapping,
                "--enable-extensions", "--lang=en-US", "about:blank"]
        self.context, self.anchor = trust()
        self.reader, outgoing = os.pipe()
        incoming, self.writer = os.pipe()
        self.process = os.posix_spawn(CHROME, args, os.environ, file_actions=[
            (os.POSIX_SPAWN_OPEN, 2, "/dev/null", os.O_WRONLY, 0),
            (os.POSIX_SPAWN_OPEN, 1, "/dev/null", os.O_WRONLY, 0),
            (os.POSIX_SPAWN_DUP2, incoming, 3), (os.POSIX_SPAWN_DUP2, outgoing, 4)])
        os.close(outgoing)
        os.close(incoming)
        self.buffer = bytearray()
        self.index = 0

    def send(self, command, session=None, **params):
        self.index += 1
        request = dict(id=self.index, method=command, params=params)
        if session:
            request["sessionId"] = session
        data = json.dumps(request).encode() + b"\0"
        check(len(data) <= 4096 and os.write(self.writer, data) == len(data), "Pipe write")
        deadline = time.monotonic() + 10
        while True:
            while b"\0" not in self.buffer:
                remaining = deadline - time.monotonic()
                if remaining <= 0 or not select.select([self.reader], [], [], remaining)[0]:
                    raise TimeoutError("CDP response timeout")
                chunk = os.read(self.reader, 65536)
                if not chunk or len(self.buffer) > 2_000_000:
                    raise ValueError("CDP response unavailable")
                self.buffer.extend(chunk)
            message, _, self.buffer = self.buffer.partition(b"\0")
            event = json.loads(message)
            if event.get("method") in ("Network.requestWillBeSent", "Network.loadingFailed"):
                check(len(self.events) < 512, "Unexpected event count")
                self.events.append(event)
            if event.get("id") == self.index:
                if "error" in event:
                    raise ValueError("CDP request failed")
                return event["result"]


    def evaluate(self, session, expression):
        answer = self.send("Runtime.evaluate", session, expression=expression,
                           awaitPromise=True, returnByValue=True)
        if "exceptionDetails" in answer:
            raise ValueError("Script evaluation failed")
        return answer["result"].get("value")

    def navigate(self, session, url):
        response = self.send("Page.navigate", session, url=url)
        check("errorText" not in response, "Page rejected")
        for _ in range(80):
            if self.evaluate(session, "location.href === " + json.dumps(url)
                             + " && document.readyState === 'complete'"):
                return
            time.sleep(0.05)
        raise TimeoutError("Navigation did not complete")

    def reload(self, session, url):
        def frame():
            return self.send("Page.getFrameTree", session)["frameTree"]["frame"]
        prior = frame()["loaderId"]
        self.send("Page.reload", session, loaderId=prior)
        for _ in range(80):
            current = frame()
            if current["loaderId"] != prior and current["url"] == url:
                if self.evaluate(session, "document.readyState === 'complete'"):
                    return
            time.sleep(0.05)
        raise TimeoutError("Reload did not commit")

    def tab(self, url):
        target = self.send("Target.createTarget", url="about:blank")
        session = self.send("Target.attachToTarget", targetId=target["targetId"],
                            flatten=True)["sessionId"]
        self.navigate(session, url)
        return session

    def options(self):
        for _ in range(100):
            targets = self.send("Target.getTargets")["targetInfos"]
            if any(t["type"] == "service_worker" and t["url"] == BASE + "background.js"
                   for t in targets):
                break
            time.sleep(0.05)
        else:
            raise TimeoutError("Extension did not start")
        self.ui = self.tab(BASE + "options.html")
        identity = self.evaluate(self.ui, "[chrome.runtime.id, chrome.runtime.getManifest().version]")
        check(identity == [EXTENSION, "0.2.14"], "Extension identity mismatch")

    def message(self, kind, **params):
        command = json.dumps(dict(type=kind, **params))
        answer = self.evaluate(self.ui, "chrome.runtime.sendMessage(" + command + ")")
        if not answer or not answer.get("ok"):
            raise ValueError("Extension message failed")
        return answer

    def settings(self):
        return self.message("getSettings")["settings"]

    def close(self):
        self.send("Browser.close")
        os.close(self.reader)
        os.close(self.writer)
        _, code = os.waitpid(self.process, 0)
        check(code == 0, "Chromium exit failed")


def trust(negative=False):
    """Issue a one-run leaf and discard both keys before opening any listener."""
    guard()
    names = ",".join("DNS:" + host for host in HOSTS if not negative or host != "media.test")
    context = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
    context.minimum_version = ssl.TLSVersion.TLSv1_3
    with tempfile.TemporaryDirectory(dir="/tmp") as directory:
        def run(*argv):
            subprocess.run(argv, check=True, cwd=directory, stdin=subprocess.DEVNULL,
                           stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, timeout=5)

        root = Path(directory)
        key = ("-newkey", "ec", "-pkeyopt", "ec_paramgen_curve:prime256v1", "-noenc")
        run("/usr/bin/openssl", "req", "-x509", *key, "-days", "1", "-subj", "/CN=FixtureCA",
            "-addext", "basicConstraints=critical,CA:TRUE,pathlen:0",
            "-addext", "keyUsage=critical,keyCertSign", "-keyout", "ca.key", "-out", "ca.pem")
        run("/usr/bin/openssl", "req", "-new", *key, "-subj", "/CN=journal.test",
            "-keyout", "key.pem", "-out", "req.pem")
        (root / "leaf.cnf").write_text(f"subjectAltName={names}\nbasicConstraints=critical,CA:FALSE\n"
                                       "extendedKeyUsage=serverAuth\nkeyUsage=critical,digitalSignature\n")
        run("/usr/bin/openssl", "x509", "-req", "-in", "req.pem", "-CA", "ca.pem",
            "-CAkey", "ca.key", "-set_serial", "2", "-days", "1", "-extfile", "leaf.cnf",
            "-out", "cert.pem")
        if sys.argv[1:] != ["--native"]:
            database = Path.home() / ".local/share/pki/nssdb"
            database.mkdir(parents=True)
            run("/usr/bin/certutil", "-N", "--empty-password", "-d", "sql:" + str(database))
            run("/usr/bin/certutil", "-A", "-d", "sql:" + str(database), "-n", "fixture",
                "-t", "P,,", "-i", "cert.pem")
        context.load_cert_chain(root / "cert.pem", root / "key.pem")
        anchor = ssl.PEM_cert_to_DER_cert((root / "ca.pem").read_text())
    return context, anchor


class Site(ThreadingHTTPServer):
    daemon_threads = False

    def __init__(self, context):
        super().__init__(("127.0.0.1", 0), Handler)
        self.context = context
        self.failed = False
        self.lock = threading.Lock()
        self.receipts = []
        self.parsed = 0
        self.connections = 0
        self.routes = routes()
        threading.Thread(target=self.serve_forever, kwargs={"poll_interval": 0.05},
                         daemon=True).start()

    def stop(self):
        self.shutdown()
        self.server_close()

    def get_request(self):
        connection, peer = super().get_request()
        self.connections += 1
        if self.connections > 256:
            self.failed = True
            connection.close()
            raise OSError("Connection budget exceeded")
        connection.settimeout(4)
        return self.context.wrap_socket(connection, server_side=True,
                                        do_handshake_on_connect=False), peer

    def handle_error(self, request, client_address):
        self.failed = True


class Handler(BaseHTTPRequestHandler):
    def parse_request(self):
        if not super().parse_request():
            return False
        with self.server.lock:
            self.server.parsed += 1
        return True

    def log_message(self, *args):
        pass

    def send_error(self, *args, **kwargs):
        self.server.failed = True
        self.close_connection = True

    def do_GET(self):
        host = self.headers.get("Host", "").partition(":")[0]
        if (host not in HOSTS or self.headers.get_all("Host") != [f"{host}:{self.server.server_port}"]
                or self.path not in self.server.routes.get(host, set())):
            self.server.failed = True
            return
        if self.path.startswith("/probe/browser/"):
            tab = int(self.path.rsplit("/", 1)[1])
            origin = f"https://{TOPS[tab]}:{self.server.server_port}"
            if self.headers.get_all("Origin") != [origin]:
                self.server.failed = True
                return
        with self.server.lock:
            if len(self.server.receipts) >= 180:
                self.server.failed = True
                return
            self.server.receipts.append((host, self.path))
        if self.path.startswith("/probe/core/"):
            self.wfile.write(native_fixture.SUCCESS)
            self.close_connection = True
            return
        if self.path.startswith("/probe/"):
            self.send_response(204)
            body = b""
        else:
            self.send_response(200)
            body = b"<!doctype html><title>Fixture</title><link rel=icon href=data:,>"
        self.send_header("Content-Type", "text/html")
        self.send_header("Cache-Control", "no-store")
        self.send_header("Access-Control-Allow-Origin", "*")
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        if body:
            self.wfile.write(body)


TOPS = ("journal.test", "journal.test", "studio.test")
ACTIVE = "1000" * 3
PAUSED = "1110"
PHASES = ("enable", "enabled_reload", "pause", "paused_reload", "resume", "resumed_reload")


def routes():
    allowed = {host: set() for host in HOSTS}
    for tab, host in enumerate(TOPS):
        allowed[host].add(f"/page/{tab}")
        for phase in range(8):
            for target in HOSTS[2:]:
                allowed[target].add(f"/probe/browser/{phase}/{tab}")
                if 1 <= phase <= 6:
                    allowed[target].add(f"/probe/core/{phase}/{tab}")
    return allowed


def native_phase(child, phase):
    """Request a live phase. Never send a policy decision across the pipe."""
    check(child.stdin.write(bytes([phase])) == 1, "Phase write failed")
    deadline = time.monotonic() + 10
    flags = bytearray()
    while len(flags) < 12:
        wait = native_fixture.remaining(deadline)
        check(select.select([child.stdout], [], [], wait)[0], "Phase timeout")
        chunk = child.stdout.read(12 - len(flags))
        check(chunk and set(chunk) <= {48, 49}, "Invalid phase reply")
        flags.extend(chunk)
    return flags.decode("ascii")


def browser_request(browser, session, port, host, path, *, bad_name=False):
    url = f"https://{host}:{port}{path}"
    browser.events.clear()
    response = browser.evaluate(session, "fetch(" + json.dumps(url)
                                + ",{credentials:'omit',cache:'no-store',redirect:'error'})"
                                  ".then(r=>r.status,()=>-1)")
    if response == 204:
        check(not bad_name, "Certificate name mismatch was accepted")
        return True
    browser.send("Runtime.evaluate", session, expression="0")
    requests = [item["params"]["requestId"] for item in browser.events
                if item["method"] == "Network.requestWillBeSent" and item["sessionId"] == session
                and item["params"]["request"]["url"] == url]
    failures = [item["params"]["errorText"] for item in browser.events
                if item["method"] == "Network.loadingFailed" and item["sessionId"] == session
                and item["params"]["requestId"] in requests]
    expected = "net::ERR_CERT_COMMON_NAME_INVALID" if bad_name else "net::ERR_BLOCKED_BY_CLIENT"
    check(response == -1 and len(requests) == 1 and failures == [expected],
          "Ambiguous network error")
    return False


def measure(browser, site, tabs, phase):
    outcomes = ""
    for index, session in enumerate(tabs):
        for host in HOSTS[2:]:
            path = f"/probe/browser/{phase}/{index}"
            delivered = browser_request(browser, session, site.server_port, host, path)
            outcomes += "1" if delivered else "0"
    return outcomes


def expectations(phase, engine):
    if phase in (0, 7):
        return "1" * 12
    if phase in (3, 4):
        # The extension pauses both Journal tabs. The broker pauses only tab 1.
        return PAUSED + (PAUSED if engine == "browser" else "1000") + "1000"
    return ACTIVE


def wanted_receipts():
    expected = []
    for phase in range(8):
        if phase in (0, 2, 4, 6):
            expected.extend((site, f"/page/{tab}") for tab, site in enumerate(TOPS))
        for engine in ("browser", "core"):
            if engine == "core" and phase in (0, 7):
                continue
            for index, bit in enumerate(expectations(phase, engine)):
                if bit == "1":
                    tab, target = divmod(index, 4)
                    expected.append((HOSTS[target + 2], f"/probe/{engine}/{phase}/{tab}"))
    return expected


def verify_receipts(receipts):
    check(receipts == wanted_receipts(), "Unexpected HTTPS receipt sequence")


def renderer_check():
    count, rss = 0, 0
    for path in Path("/proc").glob("[0-9]*/cmdline"):
        try:
            if b"--type=renderer" not in path.read_bytes().replace(b"\0", b" ").split():
                continue
            status = dict(line.split(":", 1) for line in
                          (path.parent / "status").read_text().splitlines() if ":" in line)
        except (FileNotFoundError, ProcessLookupError):
            continue
        check(int(status["Seccomp"]) == 2 and int(status["NoNewPrivs"]) == 1
              and int(status["CapEff"], 16) == 0, "Unexpected renderer privileges")
        rss += int(status["VmRSS"].split()[0])
        count += 1
    check(count >= 2 and rss > 0, "Renderer evidence missing")
    print(f"sampled_renderers={count} summed_rss_kib={rss} seccomp=2 no_new_privs=1 caps=0")


def compare(browser, site, child):
    def url(index):
        return f"https://{TOPS[index]}:{site.server_port}/page/{index}"

    check(browser.settings()["enabled"] is False, "Unexpected initial state")
    tabs = [browser.tab(url(i)) for i in range(3)]
    for tab in tabs:
        browser.send("Network.enable", tab)
    # Dedicated listener for a host excluded from the fixture certificate.
    with Site(browser.context) as negative:
        browser_request(browser, tabs[0], negative.server_port, "invalid.test", "/bad", bad_name=True)
        negative.stop()
        check(negative.connections > 0 and negative.parsed == 0, "Missing TLS negative control")
    check(measure(browser, site, tabs, 0) == "1" * 12, "Initial control failed")
    imported = browser.message("beginImport", name="lab.txt", filename="lab.txt")
    browser.message("importList", name="lab.txt", importToken=imported["token"],
                    fileImport=True, text="tracker.test\nbeacon.test\n")
    browser.message("updateSettings", patch=dict(enabled=True, mode="listed",
                                                blockResources=True, blocklist=["manual.test"]))
    decisions = []
    for phase, label in enumerate(PHASES, 1):
        if phase in (3, 5):
            pause = ["journal.test"]
            browser.message("updateSettings", patch={"pausedSites": pause if phase == 3 else []},
                            previousSites=[] if phase == 3 else pause)
        if phase % 2 == 0:
            for index, tab in enumerate(tabs):
                browser.reload(tab, url(index))
        settings = browser.settings()
        check(settings["enabled"] and settings["blockResources"] and settings["mode"] == "listed"
              and not settings.get("siteLevels") and settings["blocklist"] == ["manual.test"]
              and settings["pausedSites"] == (["journal.test"] if phase in (3, 4) else []),
              "Incorrect live settings")
        dnr = browser.evaluate(browser.ui, "Promise.all(['getDynamicRules','getSessionRules']"
                               ".map(k=>chrome.declarativeNetRequest[k]().then(r=>r.length)))")
        reference = measure(browser, site, tabs, phase)
        core = native_phase(child, phase)
        check(dnr[0] > 0 and bool(dnr[1]) == (phase in (3, 4)), "Missing DNR evidence")
        check(reference == expectations(phase, "browser") and core == expectations(phase, "core"),
              "Unexpected filtering behavior")
        decisions.extend(zip(reference, core, strict=True))
        print(f"{label} netwarden={reference} wardencore={core} dynamic={dnr[0]} session={dnr[1]}")
    browser.message("updateSettings", patch={"enabled": False})
    check(browser.settings()["enabled"] is False, "Protection still active")
    check(measure(browser, site, tabs, 7) == "1" * 12, "Final control failed")
    renderer_check()
    return decisions


def main():
    if sys.argv[1:] == ["--native"]:
        guard()
        import early_fixture
        import scene_fixture
        native_fixture.run(trust, Path("/oracle").read_bytes())
        scene_fixture.run(*trust())
        early_fixture.run(*trust())
        return
    browser = Browser()
    product = browser.send("Browser.getVersion")["product"]
    check(product.startswith("Chrome/") and all(part.isdecimal()
          for part in product[7:].split(".")), "Unexpected browser")
    print(f"browser={product} extension=NETwarden-0.2.14")
    browser.options()
    with Site(browser.context) as site:
        with native_fixture.start("--comparison", site.server_port, browser.anchor) as child:
            try:
                decisions = compare(browser, site, child)
                child.stdin.close()
                check(child.wait(timeout=3) == 0 and not child.stdout.read(1),
                      "Native service failed")
            finally:
                if child.poll() is None:
                    child.kill()
        browser.close()
        site.stop()
        check(not site.failed and site.parsed == len(site.receipts), "Unrecognized HTTPS traffic")
        verify_receipts(site.receipts)
        matched = sum(left == right for left, right in decisions)
        print(f"validated={len(decisions)} matched={matched} "
              f"scoped_pause_differences={len(decisions) - matched} "
              f"controls={2 * len(ACTIVE)} receipts={len(site.receipts)}")


if __name__ == "__main__":
    try:
        main()
    except Exception:
        # Never echo DevTools messages, paths or browser output.
        raise SystemExit("Private reference session failed") from None
