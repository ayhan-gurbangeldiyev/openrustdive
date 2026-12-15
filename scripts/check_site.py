"""Check project-relative links and browser assets without network access."""
import json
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
        self.targets = set()

    def handle_starttag(self, tag, attrs):
        data = dict(attrs)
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
for link in page.targets:
    if link.startswith("#"):
        assert link[1:] in page.ids, link
    elif not link.startswith("https://"):
        assert not link.startswith("/") and ".." not in link, link
        assert (SITE / link).is_file(), link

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
assert ET.parse(SITE / "sitemap.xml").findtext(".//{*}loc") == URL
assert URL + "sitemap.xml" in (SITE / "robots.txt").read_text()
print("Project paths, anchors, titles, sitemap and icon sizes verified.")
