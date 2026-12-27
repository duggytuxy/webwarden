"""Generate and independently verify the cross-platform window workload."""

from hashlib import sha256
import json
import sys


def cases():
    yield "init", -1, None
    for cycle in range(90):
        page = cycle % 5
        yield f"navigate {page}", page, None
        yield "set tab pause", page, 0
        yield "set tab enhanced", page, 3
        risk = 5 + cycle % 3
        yield f"navigate {risk}", risk, None
        yield "navigate -1", -1, None
        following = (page + 1) % 5
        yield f"navigate {following}", following, None


def expected(sequence, site, choice):
    page = 0 <= site < 5
    level = choice if choice is not None else 2
    received = (1 if level else 3) if page else 0
    warning = ("suspicious", "malicious", "disclosure")[site - 5] if site >= 5 else "none"
    data = dict(seq=sequence, id=1, site=site, context=0, tabLevel=choice, siteLevel=None,
                containerLevel=None, profile=2, level=level,
                source="profile" if choice is None else "tab", risk=warning,
                blocked=4 - received if page else int(site >= 5),
                cosmetic=max(0, level - 1) if page else 0, siteChoice=2, containerChoice=2)
    marker = "JCASN"[site] if page else "-"
    header = f"WW3 {received} {marker} " + json.dumps(data, separators=(",", ":")) + "#"
    if page:
        row = marker + "MMMM" + (marker * 2 if level else "TT") + marker
        header += marker * 8 + row * 6 + marker * 8
    return header.encode("ascii"), received


REFERENCE = "13335f144fb43a6d42c915619183c865797c69e12dd8ab175c9f8642425f1f9d"


def unpack(encoded):
    pixels = bytearray()
    last, previous = None, 0
    tokens = iter(encoded)
    for token in tokens:
        if token < 32:
            raise ValueError("Invalid run")
        color, size = 65 + token % 16, token // 16 - 1
        if size == 14:
            extra = next(tokens, 0)
            if extra < 32:
                raise ValueError("Invalid extension")
            size += extra - 32
        if (last == color and previous != 237) or len(pixels) + size > 35_000:
            raise ValueError("Noncanonical or oversized run")
        pixels.extend(bytes([color]) * size)
        last, previous = color, size
    if len(pixels) != 35_000:
        raise ValueError("Truncated scene")
    return bytes(pixels)


def verify(stream):
    digest = sha256()
    scenes = {}
    counts = [0, 0, 0]
    for seq, (_, site, choice) in enumerate(cases(), 1):
        wanted, received = expected(seq, site, choice)
        frame = stream.readline(4097)
        if len(frame) > 4096 or not frame.startswith(wanted) or not frame.endswith(b"\n"):
            raise ValueError(f"Unexpected response at command {seq}")
        pixels = frame[len(wanted):-1]
        if received:
            pixels = unpack(pixels)
            if scenes.setdefault(site, pixels) != pixels:
                raise ValueError("Unstable scene")
        elif pixels:
            raise ValueError("Unexpected local frame")
        # Reconstruct the original record to check every field and every
        # pixel against the independently measured uncompressed reference.
        digest.update(b"WW2 " + wanted[4:] + pixels + b"\n")
        counts[0] += received
        counts[1] += bool(received)
        counts[2] += not received
    if stream.read(1) or len(set(scenes.values())) != 5 or counts != [540, 360, 181]:
        raise ValueError("Unexpected session totals")
    if digest.hexdigest() != REFERENCE:
        raise ValueError("Scene or response differs from the original reference")
    return digest.hexdigest()


if __name__ == "__main__":
    if sys.argv[1:] == ["--commands"]:
        for index, (command, _, _) in enumerate(cases()):
            sys.stdout.buffer.write(f"{index} {command}\n".encode("ascii"))
    elif sys.argv[1:] == ["--check"]:
        print("frames=541 rendered=360 local=181 receipts=540 decoded_sha256=" + verify(sys.stdin.buffer))
    else:
        raise SystemExit("Select --commands or --check")
