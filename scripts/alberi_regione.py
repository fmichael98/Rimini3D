#!/usr/bin/env python3
"""Gli alberi di Rimini misurati dall'alto, dai rilievi della Regione Emilia-Romagna già nella repo.

OpenStreetMap sa dove stanno pochi alberi (159 punti e 76 filari nell'istantanea del dicembre 2026) e
quasi mai che cosa sono o quanto sono alti. Qui si misura ciò che la mappa non dice:

* **dove c'è un albero e quanto è alto**: dal modello delle altezze sul suolo (`data/regione/altezze.json.gz`:
  superfici meno terreno, una cella al metro). Fuori dagli edifici della mappa, dall'acqua, dai ponti e dalle
  mura, ogni cima più alta di 4 m è una chioma. ATTENZIONE alla precisione: il 94% dell'area viene dal modello
  delle superfici del 2008 (celle di 2 m, da fotogrammetria: altezza ±2 m, posizione ±2 m, e gli alberi sono
  quelli di allora); solo l'angolo verso il mare viene dal laser del 2019 (celle di 1 m, ±0,5 m);
* **quanto è larga la chioma**: l'area delle celle attorno alla cima che stanno sopra metà della sua altezza
  (±2 m col modello del 2008);
* **sempreverde o no**: l'ortofoto 2023-24 è un volo con poche foglie. Una chioma che vi appare verde oliva
  è un sempreverde; una che lascia vedere il suolo tra i rami è spogliante. Dove c'è un dettaglio a 20 cm
  (`data/regione/dettagli/*.jpg`) si guarda quello, altrove la foto di tutta la città a 1 m;
* **il portamento**: di un sempreverde lo dice la sagoma misurata (stretto e alto: cipresso; largo e alto: pino a
  ombrello; il resto: chioma tonda da leccio). È una deduzione, non un riconoscimento. La specie è scritta solo
  dove una fonte la dice per quel luogo, o dove l'albero è stato guardato sull'ortofoto a 20 cm: sta in
  `data/osm/alberi-visti.json`, con la fonte accanto.

Scrive `data/osm/alberi.json`: le misure degli alberi e dei filari della mappa (`misure`, per elemento, con le
parole di OpenStreetMap: `height`, `diameter_crown`, `leaf_cycle`, `form`, `count`) e gli alberi che la mappa
non ha (`alberi`: latitudine, longitudine e le stesse parole). Il gioco legge solo quel file.

Uso:  python3 scripts/alberi_regione.py --altezze FILE [--controllo cartella]     (servono numpy, pillow, scipy)

`--altezze`: le altezze della sola Regione, com'erano prima del laser nazionale (le soglie di qui e gli alberi
guardati uno per uno in `alberi-visti.json` sono tarati su quelle); il comando per averle, e che cosa fare
subito dopo, è in testa a `scripts/alberi_dal_laser.py`, che misura gli stessi alberi col laser.

Con `--controllo` salva per ogni dettaglio a 20 cm la foto con sopra ciò che ha trovato, da guardare.
"""

from __future__ import annotations

import gzip
import json
import math
import pathlib
import sys

import numpy as np
from PIL import Image, ImageDraw
from scipy import ndimage as ndi

ROOT = pathlib.Path(__file__).resolve().parent.parent
OSM = ROOT / "data" / "osm" / "centro-storico.osm.json.gz"
REGION = ROOT / "data" / "regione"
SEEN = ROOT / "data" / "osm" / "alberi-visti.json"
# A census of the trees with the species of each, if somebody ever gives one with a licence that allows it:
# a list of {"lat", "lon", "species", and whatever else was measured: "height", "diameter_crown",
# "circumference"}. What it says wins over everything deduced here.
CENSUS = ROOT / "data" / "osm" / "alberi-censimento.json"
OUT = ROOT / "data" / "osm" / "alberi.json"

# Metres for a degree, as everywhere in the project (the reader of the map has its own projection: what is
# written is always latitude and longitude).
NORTH = 110_950.0

# Below this, in metres, it is a shrub, a car, a stall; a crown the photograph shows green may be lower.
LOWEST, LOWEST_GREEN = 4.0, 3.0
# Nothing within this many metres of a building of the map: the models smear the walls outwards.
FROM_WALLS = 1.5
# The part of the height of its top a cell must reach to belong to a crown.
CROWN_PART = 0.5
# Trees closer than this are one tree (the nearer, the lower the trees): metres at 5 and at 25 m of height.
APART = (3.0, 7.0)
# A tree of the map takes the crown measured within this many metres.
NEAR = 4.0
# How far, in metres, the crown seen on the photograph may lie from the top in the height model.
SHIFT = 5.0
# Where nobody looked at the photograph, a tree without leaves on it must be this far from every building, in
# metres, unless it stands in a park of the map.
AWAY = 6.0
# The part of a crown that must look green on the photograph for the tree to be an evergreen.
GREEN = 0.45
# The same where only the photograph at one metre is there, which cannot tell a crown from a dry lawn by its grain.
GREEN_COARSE = 0.6
# How rough a crown in leaf is on a photograph at 20 cm (brightness, out of 255); a dry lawn seen through bare
# branches is between 4 and 6, and half green.
ROUGH = 6.0
# A crown green nearly all over is an evergreen even if a little smoother.
GREEN_FULL, ROUGH_FULL = 0.7, 5.0


class Grid:
    """A raster along meridians and parallels, first cell at the north-west corner."""

    def __init__(self, box: dict, cells: np.ndarray) -> None:
        self.west, self.north, self.east, self.south = (float(box[key]) for key in ("ovest", "nord", "est", "sud"))
        self.cells = cells
        self.rows, self.columns = cells.shape[:2]

    def at(self, lat, lon):
        """Row and column (fractional) of a place."""
        return (
            (self.north - lat) / (self.north - self.south) * self.rows,
            (lon - self.west) / (self.east - self.west) * self.columns,
        )

    def place(self, row, column):
        """Latitude and longitude of the middle of a cell."""
        return (
            self.north - (row + 0.5) / self.rows * (self.north - self.south),
            self.west + (column + 0.5) / self.columns * (self.east - self.west),
        )


def heights() -> tuple[Grid, np.ndarray, list[dict]]:
    """Height above the ground, cell by cell, and which survey gave each cell."""
    path = pathlib.Path(sys.argv[sys.argv.index("--altezze") + 1]) if "--altezze" in sys.argv else REGION / "altezze.json.gz"
    with gzip.open(path) as packed:
        data = json.load(packed)
    cells = np.array([np.nan if value is None else value / 10 for value in data["altezze_dm"]], dtype=np.float32)
    cells = cells.reshape(data["righe"], data["colonne"])
    which = np.full(cells.size, -1, dtype=np.int8)
    filled = 0
    stretches = data.get("modello_a_tratti", [])
    for model, length in zip(stretches[::2], stretches[1::2]):
        which[filled : filled + length] = model
        filled += length
    return Grid(data, cells), which.reshape(cells.shape), data.get("modelli", [])


def photographs() -> list[Grid]:
    """The photographs from the air: the details at 20 cm first, the whole town at 1 m last."""
    found = []
    for frame in sorted((REGION / "dettagli").glob("*.json")):
        picture = frame.with_suffix(".jpg")
        if picture.exists():
            found.append(Grid(json.loads(frame.read_text(encoding="utf-8")), np.asarray(Image.open(picture).convert("RGB"))))
            found[-1].name = frame.stem
    whole = Grid(json.loads((REGION / "ortofoto.json").read_text(encoding="utf-8")), np.asarray(Image.open(REGION / "ortofoto.jpg").convert("RGB")))
    whole.name = "ortofoto"
    return found + [whole]


def looks(rgb: np.ndarray) -> tuple[np.ndarray, np.ndarray]:
    """Which pixels are the olive green of an evergreen crown in a flight with few leaves, and which look
    like a roof or a pavement in full light (red tiles, or anything nearly white)."""
    red, green, blue = (rgb[..., channel].astype(np.int16) for channel in range(3))
    bright = (red + green + blue) / 3
    olive = (red - green >= -3) & (red - green <= 12) & (green - blue >= 14) & (bright >= 50) & (bright <= 175)
    built = ((red - green > 18) & (red > 120)) | (bright > 190)
    return olive, built


def dark_leaves(rgb: np.ndarray) -> np.ndarray:
    """Which pixels are the dark grey-green of pines and holm oaks seen against the light (the pines at the
    head of the bridge of Tiberius are so). The shade on a lawn has the same colour: only a photograph at
    20 cm, where the grain tells them apart, is read this way."""
    red, green, blue = (rgb[..., channel].astype(np.int16) for channel in range(3))
    bright = (red + green + blue) / 3
    lawn = (red - green <= -4) & (green - blue >= 8)
    return (np.abs(red - green) <= 8) & (green - blue >= -3) & (green - blue < 14) & (green >= red - 4) & (bright >= 45) & (bright <= 112) & ~lawn


def seen_from_above(grid: Grid, pictures: list[Grid]) -> tuple[np.ndarray, np.ndarray, np.ndarray, np.ndarray]:
    """For every cell of the heights: the part of it that looks like an evergreen crown, the part that looks
    built, how rough it is (a crown is made of light and shade a hand apart, a lawn of the same olive is
    smooth: only a photograph at 20 cm tells; elsewhere there is no number), and how fine the photograph it
    was read on is (metres a pixel)."""
    olive = np.zeros(grid.cells.shape, np.float32)
    built = np.zeros(grid.cells.shape, np.float32)
    rough = np.full(grid.cells.shape, np.nan, np.float32)
    fine = np.full(grid.cells.shape, np.inf, np.float32)
    for picture in reversed(pictures):  # the finest last: it wins
        is_olive, is_built = looks(picture.cells)
        cell = (picture.north - picture.south) * NORTH / picture.rows
        if cell < 0.5:
            is_olive = is_olive | dark_leaves(picture.cells)
        bright = picture.cells.astype(np.float32).mean(axis=2)
        # What is left of the brightness once the mean over a metre is taken away, squared.
        ripple = (bright - ndi.uniform_filter(bright, size=max(3, round(1.0 / cell)))) ** 2
        rows, columns = np.mgrid[0 : picture.rows, 0 : picture.columns]
        lat, lon = picture.place(rows, columns)
        row, column = grid.at(lat, lon)
        row, column = np.floor(row).astype(np.int64), np.floor(column).astype(np.int64)
        inside = (row >= 0) & (row < grid.rows) & (column >= 0) & (column < grid.columns)
        index = row[inside] * grid.columns + column[inside]
        count = np.bincount(index, minlength=grid.cells.size).astype(np.float32)
        covered = count > 0
        for target, mask in ((olive, is_olive), (built, is_built)):
            share = np.bincount(index, weights=mask[inside].astype(np.float32), minlength=grid.cells.size)
            flat = target.reshape(-1)
            flat[covered] = (share[covered] / count[covered]).astype(np.float32)
        fine.reshape(-1)[covered] = cell
        if cell < 0.5:
            share = np.bincount(index, weights=ripple[inside], minlength=grid.cells.size)
            rough.reshape(-1)[covered] = np.sqrt(share[covered] / count[covered]).astype(np.float32)
    return olive, built, rough, fine


def rings(element: dict) -> list[list[tuple[float, float]]]:
    """The lines of an element of the map, as latitudes and longitudes."""
    if element["type"] == "way":
        return [[(point["lat"], point["lon"]) for point in element.get("geometry", []) if point]]
    return [
        [(point["lat"], point["lon"]) for point in member.get("geometry", []) if point]
        for member in element.get("members", [])
        if member.get("role") != "inner"
    ]


def drawn(grid: Grid, elements: list[dict], wanted, width: float | None = None) -> np.ndarray:
    """A raster of the elements of the map that `wanted` picks: filled, or as lines `width` metres wide."""
    sheet = Image.new("1", (grid.columns, grid.rows), 0)
    pen = ImageDraw.Draw(sheet)
    cell = (grid.north - grid.south) * NORTH / grid.rows
    for element in elements:
        if element["type"] == "node" or not wanted(element.get("tags", {})):
            continue
        for ring in rings(element):
            points = [(grid.at(lat, lon)[1], grid.at(lat, lon)[0]) for lat, lon in ring]
            if width is not None and len(points) >= 2:
                pen.line(points, fill=1, width=max(1, round(width / cell)))
            elif len(points) >= 3:
                pen.polygon(points, fill=1)
    if width is None:
        # A courtyard is not the building around it: trees grow there.
        for element in elements:
            if element["type"] != "relation" or not wanted(element.get("tags", {})):
                continue
            for member in element.get("members", []):
                points = [(grid.at(point["lat"], point["lon"])[1], grid.at(point["lat"], point["lon"])[0]) for point in member.get("geometry", []) if point]
                if member.get("role") == "inner" and len(points) >= 3:
                    pen.polygon(points, fill=0)
    return np.asarray(sheet, dtype=bool)


def grown(mask: np.ndarray, cells: float) -> np.ndarray:
    """A mask made larger by so many cells, all round."""
    reach = int(math.ceil(cells))
    yy, xx = np.mgrid[-reach : reach + 1, -reach : reach + 1]
    return ndi.binary_dilation(mask, structure=(yy * yy + xx * xx) <= cells * cells)


def no_trees_here(grid: Grid, elements: list[dict], window: tuple[float, float, float, float]) -> np.ndarray:
    """Where a height is not a tree: buildings and what stands like one, water, walls, bridges, railways, and
    whatever lies outside the map."""
    cell = (grid.north - grid.south) * NORTH / grid.rows
    solid = drawn(
        grid,
        elements,
        lambda tags: "building" in tags
        or "building:part" in tags
        or tags.get("man_made") in ("tower", "bridge", "chimney", "storage_tank", "pier")
        or tags.get("historic") in ("city_gate", "monument", "memorial", "castle")
        or tags.get("natural") == "water"
        or tags.get("waterway") in ("riverbank", "dock")
        or tags.get("amenity") in ("fountain",)
        or tags.get("leisure") in ("swimming_pool", "stadium"),
    )
    lines = drawn(
        grid,
        elements,
        lambda tags: tags.get("barrier") in ("city_wall", "wall", "retaining_wall")
        or tags.get("historic") == "citywalls"
        or tags.get("man_made") in ("embankment",),
        width=3.0,
    )
    carried = drawn(
        grid,
        elements,
        lambda tags: ("highway" in tags and tags.get("bridge") not in (None, "no")) or tags.get("railway") in ("rail", "platform"),
        width=9.0,
    )
    outside = np.ones(grid.cells.shape, bool)
    south, west, north, east = window
    (top, left), (bottom, right) = grid.at(north, west), grid.at(south, east)
    outside[int(top) : int(bottom), int(left) : int(right)] = False
    return grown(solid, FROM_WALLS / cell) | lines | carried | outside


def open_ground(grid: Grid, elements: list[dict]) -> tuple[np.ndarray, np.ndarray]:
    """How far each cell is from the nearest building of the map, in metres, and whether it lies in a park, a
    garden or a lawn of the map."""
    cell = (grid.north - grid.south) * NORTH / grid.rows
    built = drawn(grid, elements, lambda tags: "building" in tags or "building:part" in tags)
    green = drawn(
        grid,
        elements,
        lambda tags: tags.get("leisure") in ("park", "garden", "playground", "dog_park")
        or tags.get("landuse") in ("grass", "meadow", "forest", "village_green", "recreation_ground", "greenfield")
        or tags.get("natural") in ("grassland", "scrub", "wood"),
    )
    return ndi.distance_transform_edt(~built, sampling=cell), green


def best_nearby(field: np.ndarray, row: int, column: int, reach: int) -> tuple[float, int, int]:
    """The highest value of a field within so many cells of a cell, and where it is."""
    r0, c0 = max(0, row - reach), max(0, column - reach)
    patch = field[r0 : row + reach + 1, c0 : column + reach + 1]
    at = np.unravel_index(int(np.argmax(patch)), patch.shape)
    return float(patch[at]), r0 + int(at[0]), c0 + int(at[1])


def crowns(grid: Grid, blocked: np.ndarray, seen: tuple[np.ndarray, np.ndarray, np.ndarray]) -> list[dict]:
    """The tops of the trees and the cells of each crown."""
    olive, built, rough = seen
    cell = (grid.north - grid.south) * NORTH / grid.rows
    high = np.nan_to_num(grid.cells)
    smooth = ndi.gaussian_filter(high, 1.0 / cell)
    # A crown the photograph shows green may be lower than the others.
    green_near = ndi.maximum_filter(olive, size=5) >= 0.5
    lowest = np.where(green_near, LOWEST_GREEN, LOWEST)
    tops = (smooth == ndi.maximum_filter(smooth, size=5)) & (smooth >= lowest) & ~blocked
    rows, columns = np.nonzero(tops)
    order = np.argsort(-smooth[rows, columns])
    kept: list[tuple[int, int]] = []
    taken = np.zeros(high.shape, bool)
    for index in order:
        row, column = int(rows[index]), int(columns[index])
        if taken[row, column]:
            continue
        kept.append((row, column))
        tall = float(smooth[row, column])
        apart = APART[0] + (APART[1] - APART[0]) * min(max((tall - 5.0) / 20.0, 0.0), 1.0)
        reach = int(math.ceil(apart / cell))
        yy, xx = np.ogrid[-reach : reach + 1, -reach : reach + 1]
        disc = (yy * yy + xx * xx) * cell * cell < apart * apart
        r0, c0 = max(0, row - reach), max(0, column - reach)
        r1, c1 = min(high.shape[0], row + reach + 1), min(high.shape[1], column + reach + 1)
        taken[r0:r1, c0:c1] |= disc[r0 - row + reach : r1 - row + reach, c0 - column + reach : c1 - column + reach]
    # Every cell goes to the nearest top, if it is high enough to be of its crown and not too far from it.
    seeds = np.zeros(high.shape, np.int32)
    for number, (row, column) in enumerate(kept, start=1):
        seeds[row, column] = number
    distance, (near_row, near_column) = ndi.distance_transform_edt(seeds == 0, sampling=cell, return_indices=True)
    owner = seeds[near_row, near_column]
    top_height = smooth[near_row, near_column]
    member = (smooth >= np.maximum(top_height * CROWN_PART, 2.5)) & (distance <= top_height * 0.6 + 2.0) & ~blocked
    owner = np.where(member, owner, 0)
    found = []
    numbers = np.arange(1, len(kept) + 1)
    areas = ndi.sum_labels(np.ones(high.shape), owner, index=numbers)
    tallest = ndi.maximum(high, owner, index=numbers)
    # A photograph from the air leans what is tall away from its middle, and the two surveys are years
    # apart: the crown the height model sees may lie a few metres from where the photograph shows it. The
    # part of a crown that is green is therefore looked for on a disc as wide as the crown, moved about by
    # up to SHIFT metres: the best place is where the photograph has the tree.
    discs = {radius: ndi.uniform_filter(olive, size=2 * radius + 1) for radius in range(1, 8)}
    roofs = ndi.uniform_filter(built, size=5)
    known = ~np.isnan(rough)
    ripple = ndi.uniform_filter(np.where(known, rough, 0.0), size=5) / np.maximum(ndi.uniform_filter(known.astype(np.float32), size=5), 1e-3)
    ripple = np.where(ndi.uniform_filter(known.astype(np.float32), size=5) > 0.5, ripple, np.nan)
    # The highest thing that is not a tree within three metres of each cell: a wall, a roof.
    walls = ndi.maximum_filter(np.where(blocked, smooth, 0.0), footprint=disc_of(3.0 / cell))
    for number, (row, column) in enumerate(kept, start=1):
        area = float(areas[number - 1]) * cell * cell
        if area < 3.0:
            continue
        crown = 2.0 * math.sqrt(area / math.pi)
        top = float(smooth[row, column])
        # How much of a ring a little wider than the crown is open ground: a tree stands free on most
        # sides, the smear of a roof into a street does not.
        ring = min(max(crown * 0.5 + 3.0, 5.0), 10.0) / cell
        turns = np.arange(16) * (math.tau / 16)
        ring_rows = np.clip(np.round(row + np.sin(turns) * ring).astype(int), 0, high.shape[0] - 1)
        ring_columns = np.clip(np.round(column + np.cos(turns) * ring).astype(int), 0, high.shape[1] - 1)
        free = float(np.mean(smooth[ring_rows, ring_columns] < max(top * 0.5, 3.0)))
        radius = min(max(round(crown * 0.5 * 0.8 / cell), 1), 7)
        green, green_row, green_column = best_nearby(discs[radius], row, column, round(SHIFT / cell))
        found.append(
            {
                "row": row,
                "column": column,
                "number": number,
                "height": float(tallest[number - 1]),
                "crown": crown,
                "green": green,
                "green_at": (green_row, green_column),
                "rough": float(ripple[green_row, green_column]),
                "built": best_nearby(roofs, row, column, 2)[0],
                "free": free,
                "under_wall": bool(walls[row, column] >= top),
            }
        )
    return found, owner


def disc_of(cells: float) -> np.ndarray:
    """A round footprint so many cells in radius."""
    reach = int(math.ceil(cells))
    yy, xx = np.mgrid[-reach : reach + 1, -reach : reach + 1]
    return (yy * yy + xx * xx) <= cells * cells


def surely_a_tree(crown: dict) -> bool:
    """The same, where nobody looked at the photograph tree by tree: among houses the height model of 2008
    cannot tell a tree from the smear of a roof, so a tree that is not green on the photograph is kept only in
    a park of the map, or well clear of every building and free all round."""
    if not is_a_tree(crown):
        return False
    if crown["evergreen"]:
        return True
    return crown["free"] >= 0.75 and (crown["in_green"] or crown["from_buildings"] >= AWAY)


def is_a_tree(crown: dict) -> bool:
    """Whether a top is a tree and not the edge of a roof, as far as the surveys can tell: a crown the
    photograph shows green is one; any other must stand free on half of its sides at least, and not lean on
    a wall as high as itself."""
    if evergreen(crown):
        return crown["free"] >= 0.2 or crown["green"] >= 0.7
    return crown["free"] >= 0.5 and not crown["under_wall"] and crown["built"] < 0.6


def evergreen(crown: dict) -> bool:
    """Whether the photograph shows the crown in leaf: olive green, and rough as leaves are. Where the
    photograph is too coarse to tell rough from smooth, more of the crown must be green."""
    if math.isnan(crown["rough"]):
        return crown["green"] >= GREEN_COARSE
    return (crown["green"] >= GREEN and crown["rough"] >= ROUGH) or (crown["green"] >= GREEN_FULL and crown["rough"] >= ROUGH_FULL)


def inside(ring: list[list[float]], lat: float, lon: float) -> bool:
    """Whether a place is inside a closed line of latitudes and longitudes."""
    within = False
    for (lat_a, lon_a), (lat_b, lon_b) in zip(ring, ring[1:] + ring[:1]):
        if (lat_a > lat) != (lat_b > lat) and lon < lon_a + (lat - lat_a) / (lat_b - lat_a) * (lon_b - lon_a):
            within = not within
    return within


def metres_between(a: tuple[float, float], b: tuple[float, float]) -> float:
    """Metres between two places close to each other."""
    east = (a[1] - b[1]) * 111_320.0 * math.cos(math.radians(a[0]))
    return math.hypot(east, (a[0] - b[0]) * NORTH)


def to_line(place: tuple[float, float], line: list[tuple[float, float]]) -> float:
    """Metres from a place to a line of the map."""
    shrink = 111_320.0 * math.cos(math.radians(place[0]))
    px, py = place[1] * shrink, place[0] * NORTH
    best = math.inf
    for (lat_a, lon_a), (lat_b, lon_b) in zip(line, line[1:]):
        ax, ay, bx, by = lon_a * shrink, lat_a * NORTH, lon_b * shrink, lat_b * NORTH
        length = (bx - ax) ** 2 + (by - ay) ** 2
        along = 0.0 if length == 0 else min(max(((px - ax) * (bx - ax) + (py - ay) * (by - ay)) / length, 0.0), 1.0)
        best = min(best, math.hypot(px - ax - along * (bx - ax), py - ay - along * (by - ay)))
    return best


def habit(height: float, crown: float) -> str:
    """The habit of an evergreen from its measured outline: narrow and tall, a column; wide and tall, an
    umbrella; anything else, a round dark crown. A deduction, not a recognition."""
    if height >= 8.0 and crown <= 0.36 * height:
        return "cypress"
    if height >= 11.0 and crown >= 7.0:
        return "stone_pine"
    return "holm_oak"


def measures(crown: dict, fine: float) -> dict:
    """What was measured of a crown, in the words of the map."""
    said = {"height": round(crown["height"], 1), "diameter_crown": round(crown["crown"], 1)}
    if crown["evergreen"]:
        said["leaf_cycle"] = "evergreen"
        said["form"] = habit(crown["height"], crown["crown"])
    elif fine < 0.5:
        # Only a photograph at 20 cm shows the ground between bare branches.
        said["leaf_cycle"] = "deciduous"
    return said


def main() -> None:
    check = pathlib.Path(sys.argv[sys.argv.index("--controllo") + 1]) if "--controllo" in sys.argv else None
    with gzip.open(OSM) as packed:
        elements = json.load(packed)["elements"]
    grid, which, _ = heights()
    pictures = photographs()
    lats = [element["lat"] for element in elements if element["type"] == "node"]
    lons = [element["lon"] for element in elements if element["type"] == "node"]
    window = (min(lats), min(lons), max(lats), max(lons))
    blocked = no_trees_here(grid, elements, window)
    olive, built, rough, fine = seen_from_above(grid, pictures)
    found, _ = crowns(grid, blocked, (olive, built, rough))
    by_hand = json.loads(SEEN.read_text(encoding="utf-8")) if SEEN.exists() else {}
    from_buildings, green = open_ground(grid, elements)
    # The places somebody went through tree by tree on the photograph at 20 cm.
    looked = [(box["sud"], box["ovest"], box["nord"], box["est"]) for box in by_hand.get("guardato", [])]
    for crown in found:
        crown["evergreen"] = evergreen(crown)
        # An evergreen stands where the photograph shows it; any other, where the height model has its top.
        row, column = crown["green_at"] if crown["evergreen"] else (crown["row"], crown["column"])
        crown["place"] = tuple(float(value) for value in grid.place(row, column))
        crown["from_buildings"] = float(from_buildings[crown["row"], crown["column"]])
        crown["in_green"] = bool(green[crown["row"], crown["column"]])
        lat, lon = crown["place"]
        crown["looked"] = any(south <= lat <= north and west <= lon <= east for south, west, north, east in looked)
        crown["tree"] = is_a_tree(crown) if crown["looked"] else surely_a_tree(crown)
        crown["fine"] = float(fine[crown["row"], crown["column"]])
        crown["survey"] = int(which[crown["row"], crown["column"]])
    # Two tops of the height model on one crown of the photograph are one evergreen: the taller stays.
    found.sort(key=lambda crown: -crown["height"])
    kept: list[dict] = []
    for crown in found:
        twin = crown["evergreen"] and any(
            other["evergreen"] and metres_between(crown["place"], other["place"]) < max(3.0, 0.4 * other["crown"]) for other in kept
        )
        if not twin:
            kept.append(crown)
    found = kept
    removed = [(entry["lat"], entry["lon"]) for entry in by_hand.get("togli", [])]
    for crown in found:
        if any(metres_between(crown["place"], place) < 3.0 for place in removed):
            crown["tree"] = False
            crown["removed"] = True

    measured: dict[str, dict] = {}
    # The trees of the map, one by one: each takes the nearest crown, tree-like or not (the map says it is one).
    nodes = [element for element in elements if element["type"] == "node" and element.get("tags", {}).get("natural") == "tree"]
    for node in nodes:
        place = (node["lat"], node["lon"])
        near = [crown for crown in found if not crown.get("taken") and not crown.get("removed") and metres_between(place, crown["place"]) <= NEAR]
        if near:
            crown = min(near, key=lambda crown: metres_between(place, crown["place"]))
            crown["taken"] = True
            measured[f"node/{node['id']}"] = measures(crown, crown["fine"])
    # The rows of the map: the crowns along each belong to it, and tell how tall its trees are.
    rows = [element for element in elements if element["type"] == "way" and element.get("tags", {}).get("natural") == "tree_row"]
    for way in rows:
        line = [(point["lat"], point["lon"]) for point in way.get("geometry", []) if point]
        # A crown whose edge reaches the line is one of the row, wherever the two surveys put its middle.
        along = [
            crown
            for crown in found
            if not crown.get("taken") and not crown.get("removed") and to_line(crown["place"], line) <= min(max(NEAR, 0.5 * crown["crown"] + 2.5), 8.0)
        ]
        for crown in along:
            crown["taken"] = True
        if along:
            said = {"height": round(float(np.median([crown["height"] for crown in along])), 1)}
            green = sum(crown["evergreen"] for crown in along)
            if green * 2 > len(along):
                said["leaf_cycle"] = "evergreen"
                said["form"] = habit(said["height"], float(np.median([crown["crown"] for crown in along])))
            elif green == 0 and all(crown["fine"] < 0.5 for crown in along):
                said["leaf_cycle"] = "deciduous"
            measured[f"way/{way['id']}"] = said
    # What somebody saw, or read in a written source, wins over what was deduced.
    for label, said in by_hand.get("misure", {}).items():
        measured.setdefault(label, {}).update({key: value for key, value in said.items() if not key.startswith("_")})

    # The trees the map does not have.
    trees = []
    for crown in found:
        if not crown["tree"] or crown.get("taken"):
            continue
        lat, lon = crown["place"]
        tree = {"lat": round(lat, 6), "lon": round(lon, 6), **measures(crown, crown["fine"])}
        tree["_cima"] = tuple(round(float(value), 6) for value in grid.place(crown["row"], crown["column"]))
        if "form" in tree:
            tree["_forma"] = "dalla sagoma"
        tree["_rilievo"] = "laser 2019" if crown["survey"] == 0 else "modello 2008"
        tree["_foto"] = "20 cm" if crown["fine"] < 0.5 else "1 m"
        if crown["looked"]:
            tree["_guardato"] = "sì"
        trees.append(tree)
    for entry in by_hand.get("aggiungi", []):
        trees.append({**entry, "_come": "visto sull'ortofoto a 20 cm"})
    # What somebody saw of one tree: the nearest within four metres takes what is written.
    for entry in by_hand.get("correggi", []):
        place = (entry["lat"], entry["lon"])
        near = [tree for tree in trees if metres_between(place, (tree["lat"], tree["lon"])) <= 4.0]
        if near:
            tree = min(near, key=lambda tree: metres_between(place, (tree["lat"], tree["lon"])))
            tree.update({key: value for key, value in entry.items() if key not in ("lat", "lon") and not key.startswith("_")})
            tree["_forma"] = entry.get("_perché", "visto sull'ortofoto a 20 cm")
    by_label = {f"{element['type']}/{element['id']}": element for element in elements}
    for zone in by_hand.get("zone", []):
        # A place is a closed line written out, or an element of the map.
        outline = zone.get("contorno") or [list(point) for point in rings(by_label[zone["elemento"]])[0]]
        for tree in trees:
            if not inside(outline, tree["lat"], tree["lon"]):
                continue
            only = zone.get("solo")
            if (only and tree.get("leaf_cycle") != only) or tree.get("form") == zone.get("non", ""):
                continue
            if tree.get("_forma", "dalla sagoma") != "dalla sagoma":
                continue  # somebody looked at this one
            tree["form"] = zone["form"]
            tree["_forma"] = zone["nome"]
            if "species" in zone:
                tree["species"] = zone["species"]
    counted = json.loads(CENSUS.read_text(encoding="utf-8")) if CENSUS.exists() else []
    for entry in counted:
        said = {key: value for key, value in entry.items() if key not in ("lat", "lon") and not key.startswith("_")}
        place = (entry["lat"], entry["lon"])
        on_map = [node for node in nodes if metres_between(place, (node["lat"], node["lon"])) <= 3.0]
        near = [tree for tree in trees if metres_between(place, (tree["lat"], tree["lon"])) <= 3.0]
        if on_map:
            measured.setdefault(f"node/{on_map[0]['id']}", {}).update({"form": None, **said})
        elif near:
            tree = min(near, key=lambda tree: metres_between(place, (tree["lat"], tree["lon"])))
            tree.pop("form", None)
            tree.update({**said, "lat": entry["lat"], "lon": entry["lon"], "_forma": "censimento"})
        else:
            trees.append({**entry, "_come": "censimento"})
    for said in measured.values():
        if said.get("form", "") is None:
            del said["form"]
    # Nothing stands in the water: a crown that the photograph shows over the bank goes back to where the
    # height model has its top, and what is still in the water is left out and said.
    water = drawn(grid, elements, lambda tags: tags.get("natural") == "water" or tags.get("waterway") in ("riverbank", "dock"))
    water = grown(water, 1.0)

    def wet(tree: dict) -> bool:
        row, column = grid.at(tree["lat"], tree["lon"])
        return bool(water[min(max(int(row), 0), grid.rows - 1), min(max(int(column), 0), grid.columns - 1)])

    for tree in trees:
        if wet(tree) and "_cima" in tree:
            tree["lat"], tree["lon"] = tree["_cima"]
    drowned = [tree for tree in trees if wet(tree)]
    if drowned:
        print(f"lasciati fuori perché in acqua: {len(drowned)}")
    trees = [tree for tree in trees if not wet(tree)]
    for tree in trees:
        tree.pop("_cima", None)
    trees.sort(key=lambda tree: (tree["lat"], tree["lon"]))

    note = (
        "Gli alberi misurati dall'alto, dai rilievi della Regione Emilia-Romagna (dati aperti, CC BY 4.0). Lo scrive "
        "scripts/alberi_regione.py, che dice come: non modificare a mano (ciò che si vede a occhio o si legge in una fonte va in "
        "alberi-visti.json). 'misure': alberi e filari della mappa, per elemento. 'alberi': quelli che la mappa non ha. Altezze "
        "(height) e chiome (diameter_crown) in metri: dal modello delle superfici del 2008 (celle di 2 m: +-2 m, e gli alberi "
        "sono quelli di allora) o dal laser del 2019 (celle di 1 m: +-0,5 m), detto albero per albero in '_rilievo'. Posizione "
        "+-2 m (+-3 m per gli spoglianti, che stanno dove li mette il modello delle altezze). 'leaf_cycle' dall'ortofoto "
        "2023-24, volo con poche foglie. 'form' con '_forma': 'dalla sagoma' e' dedotto da altezza e larghezza, non "
        "riconosciuto; con il nome di un luogo viene da una fonte scritta per quel luogo (alberi-visti.json)."
    )
    OUT.write_text(json.dumps({"_nota": note, "misure": dict(sorted(measured.items())), "alberi": trees}, ensure_ascii=False, indent=1) + "\n", encoding="utf-8")
    evergreens = sum(tree.get("leaf_cycle") == "evergreen" for tree in trees)
    print(f"cime: {len(found)}; alberi nuovi: {len(trees)} ({evergreens} sempreverdi); misure di elementi della mappa: {len(measured)}")
    print(f"alberi della mappa: {len(nodes)} punti ({sum(label.startswith('node/') for label in measured)} con una chioma misurata), {len(rows)} filari ({sum(label.startswith('way/') for label in measured)} misurati)")
    if check is not None:
        check.mkdir(parents=True, exist_ok=True)
        json.dump([{key: value for key, value in crown.items() if key != "green_at"} for crown in found], open(check / "cime.json", "w"))


if __name__ == "__main__":
    main()
