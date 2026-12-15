"""Check project-relative links and browser assets without network access."""
import json
import re
import struct
import xml.etree.ElementTree as ET
from html.parser import HTMLParser
from pathlib import Path

SITE = Path(__file__).resolve().parents[1] / "site"
URL = "https://ayhan-gurbangeldiyev.github.io/openrustdive/"


class Links(HTMLParser):
    def __init__(self):
        super().__init__()
        self.ids = set()
        self.meta = {}
        self.canonical = None
        self.targets = set()

    def handle_starttag(self, tag, attrs):
        data = dict(attrs)
        if tag == "meta":
            self.meta[data.get("property") or data.get("name")] = data.get("content")
        if tag == "link" and data.get("rel") == "canonical":
            self.canonical = data["href"]
        if "id" in data:
            assert data["id"] not in self.ids, data["id"]
            self.ids.add(data["id"])
        if tag == "img":
            assert "alt" in data
        for key in ("href", "src"):
            if key in data:
                self.targets.add(data[key])
        if "srcset" in data:
            for source in data["srcset"].split(","):
                self.targets.add(source.split()[0])


def dimensions(png):
    assert png[:8] == b"\x89PNG\r\n\x1a\n"
    return struct.unpack_from(">II", png, 16)


page = Links()
html = (SITE / "index.html").read_text(encoding="utf-8")
page.feed(html)
assert "<title>OpenRustDive — Speak. See. Act.</title>" in html
assert URL + "social.png" in html
manifest = json.loads((SITE / "site.webmanifest").read_text())
assert manifest["scope"] == manifest["start_url"] == "./"
icons = {entry["sizes"]: entry["src"] for entry in manifest["icons"]}
for size in (16, 32, 96, 180, 192, 512):
    spec = f"{size}x{size}"
    if size >= 192:
        name = icons[spec]
        assert name == f"android-chrome-{spec}.png"
    else:
        name = "apple-touch-icon.png" if size == 180 else f"favicon-{spec}.png"
        assert name in page.targets
    assert dimensions((SITE / name).read_bytes()) == (size, size)

ico = (SITE / "favicon.ico").read_bytes()
assert struct.unpack_from("<HHH", ico) == (0, 1, 3)
for index, size in enumerate((16, 32, 48)):
    width, height, length, start = struct.unpack_from("<BB6xII", ico, 6 + index * 16)
    assert dimensions(ico[start:start + length]) == (width, height) == (size, size)

assert dimensions((SITE / "social.png").read_bytes()) == (1200, 630)
locations = {node.text for node in ET.parse(SITE / "sitemap.xml").findall(".//{*}loc")}
assert locations == {URL, URL + "privacy.html"}
assert URL + "sitemap.xml" in (SITE / "robots.txt").read_text()
summary = (SITE / "llms.txt").read_text(encoding="utf-8")
descriptions = set()
for filename, canonical in [("index.html", URL), ("privacy.html", URL + "privacy.html")]:
    content = (SITE / filename).read_text(encoding="utf-8")
    parsed = Links()
    parsed.feed(content)
    assert parsed.canonical == parsed.meta["og:url"] == canonical
    assert canonical in summary
    assert parsed.meta["description"] == parsed.meta["og:description"]
    descriptions.add(parsed.meta["description"])
    assert parsed.meta["og:image"] == URL + "social.png"
    assert "noindex" not in parsed.meta["robots"]
    for target in parsed.targets:
        if target.startswith("#"):
            assert target[1:] in parsed.ids, target
        elif not target.startswith("https://"):
            local, _, fragment = target.partition("#")
            assert "/" not in local and (SITE / local).is_file(), local
            if fragment:
                assert local == "index.html" and fragment in page.ids, fragment
    match = re.search(r'<script type="application/ld\+json">(.*?)</script>', content, re.S)
    graph = json.loads(match.group(1))["@graph"]
    entities = {entry["@type"]: entry for entry in graph}
    assert entities["Person"]["name"] == "Ayhan Gurbangeldiyev"
    assert entities["Project"]["founder"]["@id"] == entities["Person"]["@id"]
    assert entities["SoftwareSourceCode"]["codeRepository"] == (
        "https://github.com/ayhan-gurbangeldiyev/openrustdive"
    )
    kind = "Article" if filename == "index.html" else "WebPage"
    assert entities[kind]["url"] == canonical
    assert entities[kind]["about"]["@id"] == entities["SoftwareSourceCode"]["@id"]
assert len(descriptions) == 2
assert (SITE / "amber.webp").is_file()
print("Project links, icons, discovery metadata and sitemap verified.")
