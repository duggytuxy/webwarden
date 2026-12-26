"""Verify WEBwarden's Plumber score, deliver it and archive a bounded receipt."""
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess
import tempfile


REPOSITORY = "duggytuxy/webwarden"
REF = "refs/heads/main"
AUDIENCE = "https://app.getplumber.tech/ingest"
REPORTS = ("score-payload.json", "pipeline.json", "cyclonedx.json", "findings.sarif")


def check(condition, message):
    if not condition:
        raise SystemExit(message)


def validate(folder, sha):
    head = subprocess.check_output(["git", "rev-parse", "--verify", "HEAD^{commit}"],
                                   text=True).strip()
    check(re.fullmatch(r"[a-f0-9]{40}|[a-f0-9]{64}", sha) and sha == head
          and os.environ["GITHUB_REPOSITORY"] == REPOSITORY
          and os.environ["GITHUB_REF"] == REF
          and os.environ["GITHUB_EVENT_NAME"] in ("push", "workflow_dispatch"),
          "Unexpected workflow identity or checkout.")
    files = {}
    for name in (*REPORTS, "report.json"):
        path = folder / name
        check(not path.is_symlink() and path.is_file(), "Expected a regular Plumber output file.")
        with path.open("rb") as stream:
            files[name] = stream.read(8 * 1024 * 1024 + 1)
        check(len(files[name]) <= 8 * 1024 * 1024, "Oversized Plumber output.")
        check(isinstance(json.loads(files[name]), dict), "Expected a JSON report object.")

    report = json.loads(files.pop("report.json"))
    # The public payload omits the raw workflow configuration.
    report.pop("analyzedCiConfig", None)
    payload = json.loads(files["score-payload.json"])
    ci = payload.get("ci") or {}
    score = payload.get("plumberScore") or {}
    check(payload == report and "analyzedCiConfig" not in payload
          and payload.get("projectPath") == REPOSITORY
          and payload.get("analyzeBranch") == payload.get("defaultBranch") == "main"
          and ci.get("runId") == os.environ["GITHUB_RUN_ID"]
          and ci.get("runAttempt") == os.environ["GITHUB_RUN_ATTEMPT"]
          and payload.get("headCommitSha") == sha,
          "The public payload must match this main-branch report and run attempt.")
    check(payload.get("ciValid") is True and payload.get("ciMissing") is False
          and payload.get("passed") is True and payload.get("minPoints") == 100
          and score.get("score") == "A" and score.get("finalPoints") == 100,
          "Expected a passing Plumber score of A with 100 points.")
    return files


def request(url, token, *args):
    # Keep both bearer tokens off the command line. Never follow redirects.
    check(re.fullmatch(r"[A-Za-z0-9._~+/=-]+", token), "Invalid bearer token.")
    return subprocess.run(
        ["/usr/bin/curl", "--disable", "--globoff", "--proto", "=https", "--silent", "--max-time", "45",
         "--header", "@-", *args, "--url", url],
        input=f"Authorization: Bearer {token}\n".encode("ascii"),
        env={}, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, check=False)


def deliver(path):
    issuer = os.environ["ACTIONS_ID_TOKEN_REQUEST_URL"]
    if not re.fullmatch(r"https://[a-zA-Z0-9.-]+\.actions\.githubusercontent\.com/[^\s#]+", issuer):
        return 0, False
    identity = request(issuer,
                       os.environ["ACTIONS_ID_TOKEN_REQUEST_TOKEN"],
                       "--get", "--data-urlencode", "audience=" + AUDIENCE,
                       "--max-filesize", "65536", "--fail")
    if identity.returncode:
        return 0, False
    with tempfile.TemporaryDirectory() as tmp:
        reply = Path(tmp) / "response"
        result = request(f"{AUDIENCE}/github.com/{REPOSITORY}", json.loads(identity.stdout)["value"],
                         "--header", "Content-Type: application/json", "--data-binary", "@" + str(path),
                         "--output", str(reply), "--max-filesize", "8192", "--write-out", "%{http_code}")
        status = int(result.stdout or b"0")
        if result.returncode or not 200 <= status < 300:
            return status, False
        # A completed 2xx transfer is the Agent's transport acknowledgement.
        # Honor an explicit negative acknowledgement without logging the body.
        body = reply.read_bytes().strip() if reply.exists() else b""
        if not body:
            return status, True
        try:
            response = json.loads(body)
        except (ValueError, RecursionError):
            return status, False
        return status, (isinstance(response, dict) and "error" not in response
                        and response.get("accepted", True) is True)


def main():
    folder = Path(os.environ["PLUMBER_OUTPUT"])
    sha = os.environ["GITHUB_SHA"]
    files = validate(folder, sha)
    evidence = folder / "evidence"
    evidence.mkdir(mode=0o700)
    for name, data in files.items():
        (evidence / name).write_bytes(data)
    payload = files["score-payload.json"]
    agent = evidence / "agent-payload.json"
    agent.write_bytes(payload)
    try:
        status, accepted = deliver(agent)
    except (ValueError, KeyError, TypeError, OSError):
        status, accepted = 0, False
    receipt = {"httpStatus": status, "commit": sha, "ref": REF, "accepted": accepted,
               "payloadSha256": hashlib.sha256(payload).hexdigest()}
    (evidence / "agent-delivery.json").write_text(json.dumps(receipt, indent=2) + "\n")
    outcome = "Accepted" if accepted is True else "Failed"
    report = (f"# WEBwarden Plumber evidence\n\nCommit `{sha}` on `main`\n\n"
              f"**Measured score** A (100/100)\n\n**Agent delivery** {outcome} (HTTP {status})\n\n"
              "Compare the manifest digest with the GitHub job summary, then run "
              "`sha256sum -c SHA256SUMS` in the extracted bundle.\n")
    (evidence / "report.md").write_text(report)
    manifest = "".join(f"{hashlib.sha256(path.read_bytes()).hexdigest()}  {path.name}\n"
                       for path in sorted(evidence.iterdir()))
    (evidence / "SHA256SUMS").write_text(manifest)
    with open(os.environ["GITHUB_STEP_SUMMARY"], "a") as summary:
        print(report, file=summary)
        print(f"Manifest SHA-256 `{hashlib.sha256(manifest.encode()).hexdigest()}`", file=summary)
    with open(os.environ["GITHUB_OUTPUT"], "a") as output:
        print("ready=true", file=output)
    check(accepted is True and 200 <= status < 300, "Plumber Agent delivery failed.")


if __name__ == "__main__":
    main()
