"""Fetches device pictures from their makers, clears white backgrounds and names
them the way the app asks for them.

    python scripts/device-pictures.py              fetch into device-pictures/
    python scripts/device-pictures.py --publish    copy what you checked to the CDN
    python scripts/device-pictures.py --missing    list products with no picture
    python scripts/device-pictures.py --add "Fanatec" "CSL DD" <address>

Needs Pillow:  python -m pip install pillow

An address may be a picture or a product page. For a page, the picture it names
for link previews is taken, which is not always the product, so look at
device-pictures/_sheet.png and delete anything wrong before publishing.

A site that refuses (403) is left alone. One that asks us to slow down (429) is
waited for.
"""

import argparse
import io
import json
import re
import shutil
import sys
import time
import urllib.error
import urllib.parse
import urllib.request
from html.parser import HTMLParser
from pathlib import Path

try:
    from PIL import Image, ImageDraw
except ImportError:
    sys.exit("Pillow is needed: python -m pip install pillow")

ROOT = Path(__file__).resolve().parent.parent
BRANDS = ROOT / "src-tauri" / "src" / "devices" / "brands"
REVIEW = ROOT / "device-pictures"
ADDED = ROOT / "scripts" / "device-pictures.json"
CDN = Path("S:/Websites/kimdog-studios/src/kmd_cdn/KimDog_Controller/artwork/devices")
AGENT = "device-pictures/1.0"
COOL_DOWN = 6  # seconds between two requests to the same site
LONGEST_WAIT = 180

# (maker, model as the app names it, picture or product page)
SOURCES = [
    ("Simucube", "2 Pro", "https://simucube.com/en-us/simucube-2-pro/"),
    ("Simucube", "2 Sport", "https://simucube.com/en-us/simucube-2-sport/"),
    ("Simucube", "2 Ultimate", "https://simucube.com/en-us/simucube-2-ultimate/"),
    ("Fanatec", "ClubSport Shifter", "https://www.fanatec.com/us/en/p/CRD-9040002-WW"),
    ("Fanatec", "ClubSport Handbrake", "https://www.fanatec.com/us/en/p/CRD-9050002-WW"),
    ("Sim-Lab", "XB1 Handbrake", "https://sim-lab.eu/products/xb1-handbrake"),
    ("Asetek", "Invicta Wheelbase", "https://www.asetek.com/simsports/product/invicta-wheelbase/"),
    ("Simsonn", "Pedals Plus X", "https://www.simsonn.com/cdn/shop/files/Plus_X_black.png"),
    ("Heusinkveld", "Sprint Pedals",
     "https://heusinkveld.com/wp-content/uploads/2025/02/8719689204341-1-Sprint-3-pedal-set_1024x768.png"),
]


def slug(text):
    return re.sub(r"[^a-z0-9]+", "-", text.lower()).strip("-")


def target(folder, maker, model):
    """Where the app looks: <maker>/<model>.png, spaces in the maker as dashes."""
    return folder / maker.replace(" ", "-") / f"{slug(model)}.png"


def products():
    for file in sorted(BRANDS.glob("*/mod.rs")):
        text = file.read_text(encoding="utf-8")
        name = re.search(r'name: "([^"]+)"', text)
        if not name:
            continue
        for model in re.findall(r'\(\s*0x\w+,\s*0x\w+,\s*"([^"]+)"', text):
            yield name.group(1), model


class PreviewPicture(HTMLParser):
    found = None

    def handle_starttag(self, tag, attrs):
        attrs = dict(attrs)
        key = attrs.get("property") or attrs.get("name")
        if tag == "meta" and key in ("og:image", "twitter:image") and not self.found:
            self.found = attrs.get("content")


last_request = {}


def fetch(address):
    """The bytes and content type at an address, waiting as the site asks."""
    parts = urllib.parse.urlsplit(address)
    address = urllib.parse.urlunsplit(parts._replace(path=urllib.parse.quote(parts.path, safe="/%+")))
    for attempt in range(3):
        wait = last_request.get(parts.netloc, 0) + COOL_DOWN - time.monotonic()
        if wait > 0:
            time.sleep(wait)
        last_request[parts.netloc] = time.monotonic()
        try:
            request = urllib.request.Request(address, headers={"User-Agent": AGENT})
            with urllib.request.urlopen(request, timeout=30) as response:
                return response.read(20_000_000), response.headers.get_content_type()
        except urllib.error.HTTPError as error:
            if error.code != 429 or attempt == 2:
                raise
            asked = error.headers.get("Retry-After", "")
            pause = int(asked) if asked.isdigit() else 30 * (attempt + 1)
            if pause > LONGEST_WAIT:
                raise
            print(f"    {parts.netloc} asked us to slow down, waiting {pause}s")
            time.sleep(pause)


def download(address):
    data, kind = fetch(address)
    if kind == "text/html":
        page = PreviewPicture()
        page.feed(data.decode("utf-8", "replace"))
        if not page.found:
            raise ValueError("the page names no picture")
        data, kind = fetch(urllib.parse.urljoin(address, page.found))
    return Image.open(io.BytesIO(data)).convert("RGBA")


def regions(width, height, wanted):
    """Joined areas of wanted pixels, and whether each touches the edge."""
    seen = bytearray(width * height)
    for start in range(width * height):
        if seen[start] or not wanted[start]:
            continue
        seen[start] = 1
        found, todo, edge = [], [start], False
        while todo:
            at = todo.pop()
            found.append(at)
            x, y = at % width, at // width
            edge = edge or x in (0, width - 1) or y in (0, height - 1)
            for near, inside in ((at - 1, x > 0), (at + 1, x < width - 1),
                                 (at - width, y > 0), (at + width, y < height - 1)):
                if inside and not seen[near] and wanted[near]:
                    seen[near] = 1
                    todo.append(near)
        yield found, edge


def cut_out(image):
    """Clears a white studio background, including gaps such as between spokes."""
    image.thumbnail((1200, 1200), Image.LANCZOS)
    width, height = image.size
    corners = [image.getpixel(point) for point in
               ((0, 0), (width - 1, 0), (0, height - 1), (width - 1, height - 1))]
    if all(a > 250 and min(r, g, b) > 232 for r, g, b, a in corners):
        read = getattr(image, "get_flattened_data", image.getdata)
        pixels = list(read())
        white = [p[3] == 0 or min(p[:3]) > 228 for p in pixels]
        for found, edge in regions(width, height, white):
            if edge or len(found) > width * height // 1200:
                for at in found:
                    pixels[at] = (0, 0, 0, 0)
        # Drop specks left floating around the product.
        for found, _ in regions(width, height, [p[3] > 0 for p in pixels]):
            if len(found) < width * height // 1000:
                for at in found:
                    pixels[at] = (0, 0, 0, 0)
        image.putdata(pixels)
    box = image.getbbox()
    if box:
        image = image.crop(box)
    image.thumbnail((1200, 900), Image.LANCZOS)
    return image


def waiting():
    """Pictures in the review folder."""
    return sorted(path for path in REVIEW.glob("*/*.png"))


def contact_sheet():
    files = waiting()
    if not files:
        return
    sheet = Image.new("RGB", (1280, (len(files) + 3) // 4 * 250), (24, 26, 36))
    draw = ImageDraw.Draw(sheet)
    for index, path in enumerate(files):
        x, y = index % 4 * 320, index // 4 * 250
        image = Image.open(path).convert("RGBA")
        image.thumbnail((310, 220))
        sheet.paste(image, (x + 5, y + 5), image)
        draw.text((x + 8, y + 232), f"{path.parent.name}/{path.name}", fill="white")
    sheet.save(REVIEW / "_sheet.png")
    print(f"Check {REVIEW / '_sheet.png'}, delete anything wrong, then run with --publish.")


def added():
    return [tuple(entry) for entry in json.loads(ADDED.read_text("utf-8"))] if ADDED.exists() else []


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--publish", action="store_true", help="copy checked pictures to the CDN")
    parser.add_argument("--missing", action="store_true", help="list products with no picture")
    parser.add_argument("--add", nargs=3, metavar=("MAKER", "MODEL", "ADDRESS"))
    parser.add_argument("--overwrite", action="store_true", help="replace pictures already there")
    parser.add_argument("--cdn", type=Path, default=CDN, help="the CDN's devices folder")
    args = parser.parse_args()

    if not args.cdn.is_dir():
        sys.exit(f"The CDN folder was not found: {args.cdn}")
    if args.missing:
        for maker, model in products():
            if not target(args.cdn, maker, model).exists():
                print(f"{maker:14} {model:28} {target(Path('.'), maker, model).as_posix()}")
        return
    if args.publish:
        for path in waiting():
            final = args.cdn / path.relative_to(REVIEW)
            if final.exists() and not args.overwrite:
                print("kept the one already there:", final)
                continue
            final.parent.mkdir(exist_ok=True)
            shutil.move(path, final)
            print("published", final)
        return

    sources = SOURCES + added()
    if args.add:
        maker, model, address = args.add
        if not address.startswith("https://"):
            sys.exit("Use an https address.")
        sources = [(maker, model, address)]
        ADDED.write_text(json.dumps(added() + sources, indent=2) + "\n", "utf-8")

    failed = []
    for maker, model, address in sources:
        final = target(REVIEW, maker, model)
        if not args.overwrite and (final.exists() or target(args.cdn, maker, model).exists()):
            continue
        print(f"{maker} {model}")
        try:
            image = cut_out(download(address))
            final.parent.mkdir(parents=True, exist_ok=True)
            image.save(final, optimize=True)
        except Exception as error:  # One bad source must not stop the rest.
            failed.append(f"  {maker} {model}: {error}")
    if failed:
        print("Not fetched:", *failed, sep="\n")
    contact_sheet()


if __name__ == "__main__":
    main()
