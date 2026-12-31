#!/usr/bin/env python3
"""Draws the progress map: which buildings are rebuilt ad hoc, which are being worked on, which are base only.

    python3 scripts/avanzamento.py [output.png]

Reads only files of the repository (the OpenStreetMap snapshot and the corrections), so the picture always
tells what the branch it runs on contains. "Being worked on" is not written anywhere in the data: it is the
area of the work centres listed below, which must be kept in step with the roadmap (11a).
"""
import gzip
import json
import math
import sys
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

ROOT = Path(__file__).resolve().parent.parent
LAT0, LON0 = 44.0607998, 12.5676146
EAST, NORTH = 111320 * math.cos(math.radians(LAT0)), 110950
# The centres the work started from, with the radius being worked on now (metres).
CENTRES = [
    ("Piazza Cavour", 44.0607187, 12.565952, 170),
    ("Arco d'Augusto", 44.0568971, 12.5711398, 170),
    ("Ponte di Tiberio", 44.0633775, 12.5640144, 170),
    ("Stazione", 44.0639363, 12.5738775, 190),
    ("Piazza Tre Martiri", 44.0594, 12.5686, 150),
    ("Porta Montanara", 44.05733, 12.56518, 120),
    ("Borgo e viale Tiberio", 44.0655, 12.5622, 210),
    ("Castel Sismondo", 44.05971, 12.56335, 120),
    ("Porta Galliana", 44.06469, 12.56668, 70),
    ("Duomo", 44.05965, 12.57016, 110),
]
# Where somebody is at work right now: a thicker circle. The other centres are begun and wait for their turn.
NOW = {"Duomo", "Borgo e viale Tiberio"}
# The centres already asked for and waiting for their turn: drawn, not yet counted as work.
# The last word says where the name goes, so that it does not fall on another one.
QUEUED = [
    ("Anfiteatro", 44.0610, 12.5745, 90, "below"),
    ("Via San Gottardo", 44.06567, 12.55724, 130, "below"),
    ("Via Matteotti", 44.0668, 12.5667, 90, "above"),
]
# Words in the corrections that say "this was rebuilt looking at pictures of the real thing".
AD_HOC = ("front:", "elevation:", "playhouse:", "fountain:", "statue:", "bridge:", "tower:", "arch:", "gate:", "castle:", "basilica:")
DONE, LOTS, DOING, BASE = (46, 139, 87), (70, 130, 200), (235, 150, 40), (200, 196, 188)
SIZE, MARGIN, LEGEND = 1500, 30, 250


def plan(lat, lon):
    return ((lon - LON0) * EAST, (lat - LAT0) * NORTH)


def rings(element, ways):
    """The outer rings of a building, in metres."""
    if element["type"] == "way":
        return [[plan(p["lat"], p["lon"]) for p in element.get("geometry", [])]]
    out = []
    for member in element.get("members", []):
        if member.get("role") == "outer" and member.get("geometry"):
            out.append([plan(p["lat"], p["lon"]) for p in member["geometry"]])
    return out


def inside(point, ring):
    x, y = point
    hit = False
    for (x1, y1), (x2, y2) in zip(ring, ring[1:] + ring[:1]):
        if (y1 > y) != (y2 > y) and x < x1 + (y - y1) * (x2 - x1) / (y2 - y1):
            hit = not hit
    return hit


def house(entry, block):
    """A house written inside a block: its front and its depth, turned into four corners."""
    if len(entry.get("pianta", [])) >= 3:
        return [plan(*corner) for corner in entry["pianta"]]
    a, b = plan(*entry["da"]), plan(*entry["a"])
    depth = float(entry.get("profonda", 10))
    length = math.dist(a, b) or 1.0
    nx, ny = -(b[1] - a[1]) / length, (b[0] - a[0]) / length
    middle = ((a[0] + b[0]) / 2 + nx * 2, (a[1] + b[1]) / 2 + ny * 2)
    if not any(inside(middle, ring) for ring in block):
        nx, ny = -nx, -ny
    return [a, b, (b[0] + nx * depth, b[1] + ny * depth), (a[0] + nx * depth, a[1] + ny * depth)]


def main():
    out = Path(sys.argv[1]) if len(sys.argv) > 1 else Path("avanzamento.png")
    data = json.load(gzip.open(ROOT / "data/osm/centro-storico.osm.json.gz"))
    fixes = json.load(open(ROOT / "data/osm/correzioni.json", encoding="utf-8"))
    centres = [(name, *plan(lat, lon), radius) for name, lat, lon, radius in CENTRES]

    buildings, water, parks, lines = [], [], [], []
    for element in data["elements"]:
        tags = element.get("tags", {})
        if element["type"] == "node":
            continue
        shapes = [ring for ring in rings(element, None) if len(ring) >= 3]
        if not shapes:
            continue
        key = f"{element['type']}/{element['id']}"
        fix = fixes.get(key, {})
        # A bridge, an arch, a fountain are not buildings on the map, but they are rebuilt ad hoc all the same.
        rebuilt = isinstance(fix, dict) and any(word.startswith(AD_HOC) for word in fix)
        if "building" in tags or "building:part" in tags or rebuilt:
            closed = math.dist(shapes[0][0], shapes[0][-1]) < 0.5
            if rebuilt and not closed:
                lines.append(shapes[0])
            else:
                buildings.append((key, shapes))
        elif tags.get("natural") == "water" or tags.get("waterway") == "riverbank":
            water.extend(shapes)
        elif tags.get("leisure") in ("park", "garden"):
            parks.extend(shapes)

    xs = [x for _, shapes in buildings for ring in shapes for x, _ in ring]
    ys = [y for _, shapes in buildings for ring in shapes for _, y in ring]
    span = max(max(xs) - min(xs), max(ys) - min(ys))
    scale = (SIZE - 2 * MARGIN) / span
    cx, cy = (max(xs) + min(xs)) / 2, (max(ys) + min(ys)) / 2

    def px(point):
        return (SIZE / 2 + (point[0] - cx) * scale, SIZE / 2 - (point[1] - cy) * scale)

    image = Image.new("RGB", (SIZE, SIZE + LEGEND), (247, 244, 238))
    draw = ImageDraw.Draw(image, "RGBA")
    for ring in parks:
        draw.polygon([px(p) for p in ring], fill=(214, 228, 200))
    for ring in water:
        draw.polygon([px(p) for p in ring], fill=(190, 214, 232))

    counts = {"done": 0, "lots": 0, "doing": 0, "base": 0}
    houses = []
    for key, shapes in buildings:
        fix = fixes.get(key, {})
        centre = (sum(x for x, _ in shapes[0]) / len(shapes[0]), sum(y for _, y in shapes[0]) / len(shapes[0]))
        near = any(math.dist(centre, (x, y)) <= radius for _, x, y, radius in centres)
        ad_hoc = isinstance(fix, dict) and any(word.startswith(AD_HOC) for word in fix)
        state = "done" if ad_hoc else "doing" if near else "base"
        # A block told house by house is counted by its houses.
        counts[state] += 0 if isinstance(fix, dict) and fix.get("case") else 1
        colour = {"done": DONE, "doing": DOING, "base": BASE}[state]
        for ring in shapes:
            draw.polygon([px(p) for p in ring], fill=colour, outline=(120, 114, 104))
        for entry in fix.get("case", []) if isinstance(fix, dict) else []:
            houses.append((entry, shapes))
    for line in lines:
        counts["done"] += 1
        draw.line([px(p) for p in line], fill=DONE, width=9)
    for entry, block in houses:
        # Only what somebody saw: a house of the cadastre with everything else guessed is not one.
        by_hand = "_catasto" not in entry and "STIMA tutto il resto" not in entry.get("_nota", "")
        counts["done" if by_hand else "lots"] += 1
        draw.polygon([px(p) for p in house(entry, block)], fill=DONE if by_hand else LOTS, outline=(60, 60, 60))

    bold = ImageFont.truetype("/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf", 30)
    plain = ImageFont.truetype("/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf", 28)
    for name, x, y, radius in centres:
        left, top = px((x - radius, y + radius))
        right, bottom = px((x + radius, y - radius))
        draw.ellipse([left, top, right, bottom], outline=(200, 30, 30, 255) if name in NOW else (200, 90, 20, 255), width=9 if name in NOW else 3)
        at = (right + 10, (top + bottom) / 2 - 18) if name == "Duomo" else (left + 8, top - 38)
        draw.text(at, f"{name} (ora)" if name in NOW else name, font=bold, fill=(120, 50, 10), stroke_width=4, stroke_fill=(247, 244, 238))

    small = ImageFont.truetype("/usr/share/fonts/truetype/dejavu/DejaVuSans-Oblique.ttf", 24)
    for name, lat, lon, radius, side in QUEUED:
        x, y = plan(lat, lon)
        left, top = px((x - radius, y + radius))
        right, bottom = px((x + radius, y - radius))
        draw.ellipse([left, top, right, bottom], outline=(120, 110, 150, 255), width=2)
        label = f"{name} (in coda)"
        at = {"below": (left + 4, bottom + 4), "above": (left - 40, top - 32), "right": (right + 8, (top + bottom) // 2 - 14)}[side]
        draw.text(at, label, font=small, fill=(80, 70, 120), stroke_width=3, stroke_fill=(247, 244, 238))

    total = sum(1 for _ in buildings)
    rows = [
        (DONE, f"Ricostruito da immagini e misure, già nell'anteprima: {counts['done']}"),
        (LOTS, f"Diviso in case vere dal catasto (non ancora dalle foto): {counts['lots']}"),
        (DOING, f"Zone cominciate (cerchi; rosso spesso = al lavoro ora): {counts['doing']}"),
        (BASE, f"Solo struttura di base (mappa + altezze): {counts['base']}"),
    ]
    for i, (colour, text) in enumerate(rows):
        y = SIZE + 18 + i * 54
        draw.rectangle([MARGIN, y, MARGIN + 44, y + 38], fill=colour, outline=(90, 86, 80))
        draw.text((MARGIN + 60, y + 2), text, font=plain, fill=(40, 36, 32))
    draw.text((SIZE - 500, SIZE + 200), f"edifici e case in tutto: {sum(counts.values())}", font=plain, fill=(110, 104, 96))
    image.save(out)
    print(out, counts, "of", total)


if __name__ == "__main__":
    main()
