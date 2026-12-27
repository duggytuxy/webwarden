"""Build the offline browser controls as a self-contained HTML file."""
from pathlib import Path
from base64 import b64encode
from hashlib import sha256
import json

ROOT = Path(__file__).resolve().parent
OUTPUT = ROOT.parent / "build"


def encoded(blob):
    return b64encode(blob).decode("ascii")


def policy(text):
    return "'sha256-" + encoded(sha256(text.encode("utf-8")).digest()) + "'"


def build():
    source = json.loads((ROOT / "en.json").read_text())
    french = json.loads((ROOT / "fr.json").read_text())
    if source.keys() != french.keys():
        raise ValueError("Mismatched UI translations")
    labels = json.dumps([source, french], ensure_ascii=True).replace("<", "\\u003c")
    script = '"use strict";\nconst strings=' + labels + ';\n' + (ROOT / "security.js").read_text() + "\n" + (ROOT / "app.js").read_text()
    font = encoded((ROOT / "jakarta.woff2").read_bytes())
    css = ("@font-face{font-family:Jakarta;font-weight:200 800;src:url(data:font/woff2;base64,"
           + font + ") format('woff2')}\n" + (ROOT / "ui.css").read_text())
    logo = encoded((ROOT.parent / "branding" / "orbit" / "logo.png").read_bytes())
    csp = ("default-src 'none'; script-src " + policy(script) + "; style-src " + policy(css)
           + "; font-src data:; img-src data:; base-uri 'none'; form-action 'none'; "
           + "object-src 'none'; connect-src 'none'; frame-src 'none'; worker-src 'none'")
    result = f'''<!doctype html>
<html lang="fr"><head><meta charset="utf-8">
<meta http-equiv="Content-Security-Policy" content="{csp}">
<meta name="referrer" content="no-referrer">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>WEBwarden · 0.0.1 · UI</title>
<link rel="icon" href="data:,"><style>{css}</style></head>
<body><template id="brand"><img alt="" src="data:image/png;base64,{logo}"></template>
<div id="app"></div><div class="sr" id="status" role="status"></div>
<script>{script}</script></body></html>'''
    OUTPUT.mkdir(mode=0o700, exist_ok=True)
    (OUTPUT / "WEBwarden.html").write_text(result, encoding="utf-8")


if __name__ == "__main__":
    build()
