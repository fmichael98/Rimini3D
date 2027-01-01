#!/usr/bin/env python3
"""Ricava la forma dei tetti dalle altezze misurate dall'alto dalla Regione Emilia-Romagna.

Per ogni edificio della mappa (e per ogni corpo in cui il gioco lo divide, se gli si dà l'elenco dei
corpi) prende le quote dentro il contorno, lontano dai muri, e vi adatta quattro forme:

* `piano`       una terrazza: una quota sola;
* `falda`       una falda sola: un piano che scende da un lato all'altro;
* `due_falde`   due falde con la stessa pendenza ai lati di un colmo, parallelo a uno dei due assi
                del contorno, dove sta meglio (non per forza in mezzo);
* `padiglione`  una falda che sale da ogni lato con la stessa pendenza.

Tiene la più semplice fra quelle che spiegano le quote, e scrive per ognuna direzione del colmo,
pendenza, quota di gronda e di colmo sul suolo, scarto residuo e se la misura è da credere
(`misurato`). Non è da credere dove il rilievo non basta: tetti stretti (in centro c'è solo il
modello del 2008, una quota ogni 2 m e muri sfumati su 5 m), alberi sopra, forme che nessuno dei
quattro modelli spiega. Studio e precisione: `docs/DATI.md`, «I tetti misurati dall'alto».

Legge `data/regione/altezze.json.gz` (e l'ortofoto, per scartare le chiome), i contorni di
`data/osm/centro-storico.osm.json.gz` e, se c'è, l'elenco dei corpi scritto da
`rimini-tools above` (`--corpi FILE`). Scrive `data/regione/tetti.json.gz`.

Uso:  python3 scripts/tetti_dal_laser.py [--corpi target/dall-alto/edifici.json] [--uscita FILE]
Servono numpy e Pillow. Stessi dati, stesso file: niente date né casualità.
"""

from __future__ import annotations

import gzip
import json
import math
import pathlib
import sys

import numpy

ROOT = pathlib.Path(__file__).resolve().parent.parent
HEIGHTS = ROOT / "data" / "regione" / "altezze.json.gz"
PHOTO = ROOT / "data" / "regione" / "ortofoto.jpg"
MAP = ROOT / "data" / "osm" / "centro-storico.osm.json.gz"
OUT = ROOT / "data" / "regione" / "tetti.json.gz"
# The origin of the plan (the same of the game) and metres per degree there.
LAT0, LON0 = 44.0607998, 12.5676146
EAST, NORTH = 111_320.0 * math.cos(math.radians(LAT0)), 110_950.0

# How far from the walls a cell must be to be believed, in metres. A fine survey sees a wall within a
# cell. The coarse one (the model of 2008) is the town seen through frosted glass: every height is
# spread around as a bell two metres wide (measured on the walls along the streets), so a terrace 12 m
# up reads 1.3 m lower two metres and a half from its edge, which looks just like a pitch, and what
# stands around (a tree, a shed, the house across the lane) weighs as much as the roof. Only cells two
# such bells away from every wall are used.
INSET_FINE, INSET_COARSE = 1.0, 4.0
# How far from every wall a roof must get somewhere for its form to be believed, in metres (fine,
# coarse). Under the coarse survey a roof less than 17 m wide is read wrong two times out of three
# (found by blurring the fine survey as the coarse one is blurred: see the study).
DEEP_ENOUGH = (2.0, 8.5)
# A survey with cells up to this is fine.
FINE_CELL = 1.5
# Fewer cells than this away from the walls tell nothing.
FEWEST = (10, 16)
# A roof that rises less than this from eaves to top is a terrace, in metres.
LEVEL_RISE = 0.5
# A slope must explain the heights this much better than a level top to be believed.
BETTER_THAN_LEVEL = 1.35
# What is left unexplained, at most, for a measure to be believed, in metres (fine, coarse). On the
# photographs the coarse survey passed a block of several houses for one gable at half a metre.
LARGEST_SCATTER = (0.30, 0.35)
# A slope this slight is a sheet of metal, or two roofs taken for one: it is believed only if it explains
# the heights to this, in metres. Of 28 roofs of the national laser looked at on the photographs, the six
# read wrong all had such a pitch and a scatter of 0.17 or more; the two right ones, 0.06.
SLIGHT_PITCH, SLIGHT_SCATTER = 0.2, 0.12
# Under the coarse survey a pitch flatter than this is the droop of a block towards its walls, not a
# roof of tiles (which wants a quarter at least).
COARSE_PITCH = 0.18
# A form must explain this share of the cells of a roof: the rest may be chimneys, dormers, an altana.
EXPLAINED = 0.85
# Of two forms that explain the heights nearly as well (within this share) the simpler is kept.
NEARLY = 0.10
# The share of a roof under the crown of a tree beyond which nothing is said of it.
MOST_TREES = 0.3
# The photograph has the sun on it: of two slopes the one that faces the sun is the brighter. Where the sun
# stood (degrees from north turning east: the strips of the flight go from 125 to 155), how squarely a slope
# must face it to be asked (the cosine of the angle), how far from the ridge its points are taken (metres),
# and how much brighter (out of 255) the wrong slope must be for the ridge to be given up.
SUN, SQUARELY, OFF_THE_RIDGE, BRIGHTER = 140.0, 0.6, 0.8, 12.0
# A ridge this close to the edge of the roof, as a share of its width, is the top of one slope.
ONE_SLOPE = 0.18
# No roof is steeper than this (metres up per metre along), none that slopes is flatter.
PITCHES = (0.06, 1.2)
# Roofs somebody looked at on the photographs of the Region (20 cm where there is one, else 1 m) and found
# otherwise than the heights told: the building of the map, metres east and north of the origin, why.
CONTRADICTED = [
    ("relation/2970600", 394, -520, "sotto il contorno ci sono più edifici, uno moderno con la terrazza"),
    ("way/223828153", -424, -49, "più tetti accostati, non uno"),
    ("way/223828277", -142, -114, "tetti a L su più corpi, il colmo letto passa fuori"),
    ("way/223827661", 394, -488, "è uno shed a sei campate, non una terrazza"),
    ("way/223828415", -154, -534, "la fotografia non mostra un colmo"),
    ("way/223827299", 881, 567, "metà di un padiglione solo"),
    ("way/223827299", 877, 571, "metà di un padiglione solo"),
    ("way/223831932", 776, 729, "due falde, non un padiglione"),
    ("way/1328920702", 917, 605, "un padiglione, non due falde"),
    ("way/223826459", 686, 804, "un padiglione, non due falde"),
]


def plan(lat: float, lon: float) -> tuple[float, float]:
    """Metres east and north of the origin."""
    return ((lon - LON0) * EAST, (lat - LAT0) * NORTH)


def geo(east: float, north: float) -> list[float]:
    """Latitude and longitude of a point of the plan, to the centimetre."""
    return [round(LAT0 + north / NORTH, 7), round(LON0 + east / EAST, 7)]


class Survey:
    """The heights above the ground, cell by cell, with the survey each came from."""

    def __init__(self, path: pathlib.Path = HEIGHTS, photo: pathlib.Path | None = PHOTO):
        told = json.load(gzip.open(path))
        self.columns, self.rows = told["colonne"], told["righe"]
        self.heights = numpy.array([numpy.nan if value is None else value / 10.0 for value in told["altezze_dm"]], dtype=numpy.float32).reshape(self.rows, self.columns)
        runs = told.get("modello_a_tratti") or [0, self.columns * self.rows]
        self.model = numpy.repeat(numpy.array(runs[0::2], dtype=numpy.int8), numpy.array(runs[1::2])).reshape(self.rows, self.columns)
        self.models = told.get("modelli", [])
        self.cells = [float(model.get("cella_m") or 1.0) for model in self.models]
        self.source, self.licence, self.taken = told.get("fonte", ""), told.get("licenza", ""), told.get("scaricato", "")
        west, north = plan(told["nord"], told["ovest"])
        east, south = plan(told["sud"], told["est"])
        self.west, self.north = west, north
        self.step_x, self.step_y = (east - west) / self.columns, (north - south) / self.rows
        self.trees = numpy.zeros(self.heights.shape, dtype=bool)
        self.light = None
        if photo is not None and photo.exists():
            from PIL import Image  # noqa: PLC0415

            picture = numpy.asarray(Image.open(photo).convert("RGB"), dtype=numpy.int16)
            if picture.shape[:2] == self.heights.shape:
                red, green, blue = picture[..., 0], picture[..., 1], picture[..., 2]
                self.light = picture.mean(axis=-1)
                # Leaves: greener than red and blue alike. Roofs are never so.
                self.trees = (green > red + 6) & (green > blue + 6)

    def window(self, ring: list[tuple[float, float]], margin: int = 1):
        """The rows and columns that hold a ring, with a margin, and the middle of each of their cells."""
        xs, ys = [point[0] for point in ring], [point[1] for point in ring]
        left = max(0, int((min(xs) - self.west) / self.step_x) - margin)
        right = min(self.columns, int((max(xs) - self.west) / self.step_x) + 1 + margin)
        top = max(0, int((self.north - max(ys)) / self.step_y) - margin)
        bottom = min(self.rows, int((self.north - min(ys)) / self.step_y) + 1 + margin)
        if right <= left or bottom <= top:
            return None
        east, north = numpy.meshgrid(self.west + (numpy.arange(left, right) + 0.5) * self.step_x, self.north - (numpy.arange(top, bottom) + 0.5) * self.step_y)
        return (slice(top, bottom), slice(left, right)), east, north


def within(rings: list[list[tuple[float, float]]], east, north):
    """Which points are inside the rings, by the even-odd rule: the first is the outline, the others its yards."""
    inside = numpy.zeros(east.shape, dtype=bool)
    for ring in rings:
        for (x1, y1), (x2, y2) in zip(ring, ring[1:] + ring[:1]):
            if y1 != y2:
                inside ^= ((y1 > north) != (y2 > north)) & (east < (x2 - x1) * (north - y1) / (y2 - y1) + x1)
    return inside


def from_the_walls(rings: list[list[tuple[float, float]]], east, north):
    """How far each point is from the nearest side of the rings, in metres."""
    nearest = numpy.full(east.shape, numpy.inf)
    for ring in rings:
        for (x1, y1), (x2, y2) in zip(ring, ring[1:] + ring[:1]):
            dx, dy = x2 - x1, y2 - y1
            length = dx * dx + dy * dy
            if length == 0.0:
                continue
            along = numpy.clip(((east - x1) * dx + (north - y1) * dy) / length, 0.0, 1.0)
            nearest = numpy.minimum(nearest, numpy.hypot(east - (x1 + along * dx), north - (y1 + along * dy)))
    return nearest


def area(rings: list[list[tuple[float, float]]]) -> float:
    """The area of an outline less its yards, in m²."""
    sizes = [abs(sum(x1 * y2 - x2 * y1 for (x1, y1), (x2, y2) in zip(ring, ring[1:] + ring[:1]))) / 2.0 for ring in rings]
    return sizes[0] - sum(sizes[1:])


def middle(ring: list[tuple[float, float]]) -> tuple[float, float]:
    """The centre of gravity of an outline: by it, and by its area, the game knows which roof this is."""
    twice = sx = sy = 0.0
    for (x1, y1), (x2, y2) in zip(ring, ring[1:] + ring[:1]):
        cross = x1 * y2 - x2 * y1
        twice += cross
        sx += (x1 + x2) * cross
        sy += (y1 + y2) * cross
    if abs(twice) < 1e-9:
        return (sum(x for x, _ in ring) / len(ring), sum(y for _, y in ring) / len(ring))
    return (sx / (3.0 * twice), sy / (3.0 * twice))


def axis_of(ring: list[tuple[float, float]]) -> float:
    """The direction most of the walls run along, in radians from east, within a quarter turn."""
    weights: dict[int, float] = {}
    for (x1, y1), (x2, y2) in zip(ring, ring[1:] + ring[:1]):
        length = math.hypot(x2 - x1, y2 - y1)
        if length > 0.0:
            # Walls at right angles count together: two degrees to a bin.
            turn = math.degrees(math.atan2(y2 - y1, x2 - x1)) % 90.0
            weights[round(turn / 2.0) % 45] = weights.get(round(turn / 2.0) % 45, 0.0) + length
    best = max(sorted(weights), key=lambda turn: weights[turn] + 0.6 * (weights.get((turn + 1) % 45, 0.0) + weights.get((turn - 1) % 45, 0.0)))
    # The mean of the walls in the best bin and the two beside it.
    total = sx = sy = 0.0
    for (x1, y1), (x2, y2) in zip(ring, ring[1:] + ring[:1]):
        length = math.hypot(x2 - x1, y2 - y1)
        turn = math.degrees(math.atan2(y2 - y1, x2 - x1)) % 90.0
        if length > 0.0 and min((round(turn / 2.0) - best) % 45, (best - round(turn / 2.0)) % 45) <= 1:
            sx += length * math.cos(math.radians(turn * 4.0))
            sy += length * math.sin(math.radians(turn * 4.0))
            total += length
    return math.radians((math.degrees(math.atan2(sy, sx)) / 4.0) % 90.0) if total else 0.0


def fitted(design, heights, rounds: int = 3):
    """Least squares that leave out what stands off (chimneys, dormers, a neighbour's wall).

    Returns the coefficients, the scatter (root mean square, metres) and the share of the cells the fit
    was made on. The scatter is that of the `EXPLAINED` best cells out of all of them, whatever the fit
    left out: so a form cannot look good by explaining half a roof and calling the other half chimneys.
    """
    keep = numpy.ones(len(heights), dtype=bool)
    coefficients = numpy.zeros(design.shape[1])
    for _ in range(rounds + 1):
        coefficients = numpy.linalg.lstsq(design[keep], heights[keep], rcond=None)[0]
        off = heights - design @ coefficients
        middle = numpy.median(off[keep])
        spread = 1.4826 * numpy.median(numpy.abs(off[keep] - middle)) + 0.05
        kept = numpy.abs(off - middle) < 2.5 * spread
        if kept.sum() < EXPLAINED * len(heights) or (kept == keep).all():
            break
        keep = kept
    squares = numpy.sort((heights - design @ coefficients) ** 2)[: max(1, math.ceil(EXPLAINED * len(heights)))]
    return coefficients, float(numpy.sqrt(squares.mean())), float(keep.mean())


def forms(used, east, north, heights, depth, ring, axis: float) -> dict[str, dict]:
    """Every form against the heights of the cells used (`used` picks them in the window; `heights`
    are theirs). Every form is a sum of simple shapes, so plain least squares find its measures."""
    ones = numpy.ones(len(heights))
    found: dict[str, dict] = {}
    level, scatter, kept = fitted(ones[:, None], heights)
    found["piano"] = {"scarto": scatter, "tenute": kept, "cima": float(level[0]), "gronda": float(level[0]), "pendenza": 0.0}
    # Two slopes on the sides of a ridge along either axis of the outline, wherever across it fits best;
    # at the very edge it is one slope.
    for turn in (axis, axis + math.pi / 2.0):
        along = (math.cos(turn), math.sin(turn))
        across = (-along[1], along[0])
        reach = [x * across[0] + y * across[1] for x, y in ring]
        low, high = min(reach), max(reach)
        if high - low < 1.0:
            continue
        place = east * across[0] + north * across[1]
        bearing = (90.0 - math.degrees(turn)) % 360.0
        for share in numpy.linspace(0.0, 1.0, 21):
            ridge = low + share * (high - low)
            (pitch, top), scatter, kept = fitted(numpy.c_[-numpy.abs(place[used] - ridge), ones], heights, rounds=2)
            if not PITCHES[0] <= pitch <= PITCHES[1]:
                continue
            longer = max(ridge - low, high - ridge)
            one = min(share, 1.0 - share) < ONE_SLOPE
            name = "falda" if one else "due_falde"
            if name not in found or scatter < found[name]["scarto"]:
                found[name] = {
                    "scarto": scatter,
                    "tenute": kept,
                    "pendenza": float(pitch),
                    "cima": float(top),
                    "gronda": float(top - pitch * longer),
                    # Along the ridge, in degrees from north turning east, within half a turn.
                    "colmo": bearing % 180.0,
                    # Where the ridge is across the roof: -1 and 1 its two edges, 0 the middle. Positive
                    # towards the left of who looks along `colmo` (so it changes sign with the half turn).
                    "sfalsato": float(2.0 * share - 1.0) * (1.0 if bearing < 180.0 else -1.0),
                    # For one slope: which way it comes down, in degrees from north turning east.
                    "scende": (90.0 - math.degrees(math.atan2(across[1], across[0])) + (180.0 if share >= 0.5 else 0.0)) % 360.0,
                }
    (pitch, eaves), scatter, kept = fitted(numpy.c_[depth[used], ones], heights)
    if PITCHES[0] <= pitch <= PITCHES[1]:
        found["padiglione"] = {"scarto": scatter, "tenute": kept, "pendenza": float(pitch), "gronda": float(eaves), "cima": float(eaves + pitch * depth.max())}
    return found


def chosen(found: dict[str, dict], fine: bool) -> tuple[str, bool, str]:
    """The simplest form that explains the heights, whether it is to be believed, and if not why."""
    level = found["piano"]
    sloped = {name: form for name, form in found.items() if name != "piano" and form["cima"] - form["gronda"] >= LEVEL_RISE}
    largest = LARGEST_SCATTER[0 if fine else 1]
    if not sloped:
        return "piano", level["scarto"] <= largest, "" if level["scarto"] <= largest else "quote sparse"
    best = min(sloped, key=lambda name: sloped[name]["scarto"])
    # Simpler first: one slope, two, a slope from every side.
    for name in ("falda", "due_falde", "padiglione"):
        if name in sloped and sloped[name]["scarto"] <= sloped[best]["scarto"] * (1.0 + NEARLY) + 0.01:
            best = name
            break
    if level["scarto"] <= sloped[best]["scarto"] * BETTER_THAN_LEVEL:
        # A slope explains little more than a level top.
        if level["scarto"] <= largest * 0.6:
            return "piano", True, ""
        return best, False, "non si distingue da un tetto piano"
    if sloped[best]["scarto"] > largest:
        return best, False, "nessuna forma spiega le quote"
    if fine and sloped[best]["pendenza"] < SLIGHT_PITCH and sloped[best]["scarto"] > SLIGHT_SCATTER:
        return best, False, "pendenza lieve e quote che non tornano: più tetti accostati"
    if not fine and sloped[best]["pendenza"] < COARSE_PITCH:
        return best, False, "pendenza troppo lieve per crederci con questo rilievo"
    if not fine and best == "falda":
        # Seen through the coarse survey, the step between a high body and a low one is a ramp: on the
        # photographs the one slope it found was a block of houses.
        return best, False, "con questo rilievo una falda unica non si distingue da un salto fra due corpi"
    return best, True, ""


def lit_wrong(survey: Survey, where, inside, east, north, ring, form: dict) -> bool:
    """Whether the photograph has the light on the slope that should be in the shade: then the ridge is not
    where the heights were taken to put it, or the roof was made again after they were measured."""
    if survey.light is None:
        return False
    along, sun = math.radians(form["colmo"]), math.radians(SUN)
    # Towards the left of who looks along the ridge.
    across = (-math.cos(along), math.sin(along))
    faces = across[0] * math.sin(sun) + across[1] * math.cos(sun)
    if abs(faces) < SQUARELY:
        return False
    reach = [x * across[0] + y * across[1] for x, y in ring]
    middle, half = (min(reach) + max(reach)) / 2.0, (max(reach) - min(reach)) / 2.0
    place = east * across[0] + north * across[1] - (middle + form["sfalsato"] * half)
    left, right = inside & (place > OFF_THE_RIDGE), inside & (place < -OFF_THE_RIDGE)
    if min(left.sum(), right.sum()) < FEWEST[0]:
        return False
    light = survey.light[where]
    return float(numpy.median(light[left]) - numpy.median(light[right])) * math.copysign(1.0, faces) < -BRIGHTER


def roof(survey: Survey, rings: list[list[tuple[float, float]]]) -> dict | None:
    """What the survey says of the roof over an outline (the first ring) with its yards (the others)."""
    frame = survey.window(rings[0])
    if frame is None:
        return None
    where, east, north = frame
    inside = within(rings, east, north)
    heights, models = survey.heights[where], survey.model[where]
    seen = inside & ~numpy.isnan(heights)
    if seen.sum() < 4:
        return None
    # The survey most of the roof comes from decides how its heights are read.
    model = int(numpy.bincount(models[seen].astype(numpy.int64) + 1).argmax()) - 1
    cell = survey.cells[model] if 0 <= model < len(survey.cells) else 2.0
    fine = cell <= FINE_CELL
    inset = INSET_FINE if fine else INSET_COARSE
    depth = numpy.where(inside, from_the_walls(rings, east, north), 0.0)
    used = seen & (depth >= inset) & (models == model)
    centre = middle(rings[0])
    # `area`: of the footprint, in m² (who reads the file knows by it and by `centro` which roof this
    # is); `profondo`: how far from every wall the roof gets, in metres (half its width, for a house).
    told = {
        "centro": geo(*centre),
        "area": round(area(rings), 1),
        "rilievo": model,
        "celle": int(used.sum()),
        "profondo": round(float(depth.max()), 1),
        "misurato": False,
    }
    trees = float(survey.trees[where][inside].mean())
    if used.sum() < FEWEST[0 if fine else 1] or depth.max() < DEEP_ENOUGH[0 if fine else 1]:
        return {**told, "perché": "troppo stretto per questo rilievo"}
    if trees > MOST_TREES:
        return {**told, "perché": "alberi sopra il tetto"}
    # Trees over a part of the roof are left out of the sums.
    used &= ~survey.trees[where]
    if used.sum() < FEWEST[0 if fine else 1]:
        return {**told, "perché": "alberi sopra il tetto"}
    found = forms(used, east, north, heights[used].astype(numpy.float64), depth, rings[0], axis_of(rings[0]))
    name, believed, why = chosen(found, fine)
    form = found[name]
    if believed and name == "due_falde" and lit_wrong(survey, where, inside & (depth >= 1.0), east, north, rings[0], form):
        believed, why = False, "nella fotografia la luce è sulla falda sbagliata"
    pitch, top = form["pendenza"], form["cima"]
    told.update(
        {
            "forma": name,
            "pendenza": round(pitch, 3),
            "gronda": round(form["gronda"], 2),
            "cima": round(top, 2),
            "scarto": round(form["scarto"], 2),
            "scarto_piano": round(found["piano"]["scarto"], 2),
            "misurato": believed,
        }
    )
    if name in ("falda", "due_falde"):
        told["colmo"] = round(form["colmo"], 1)
    if name == "due_falde":
        told["sfalsato"] = round(form["sfalsato"], 2)
    if name == "falda":
        told["scende"] = round(form["scende"], 1)
    if why:
        told["perché"] = why
    return told


def outlines() -> dict[str, list[list[tuple[float, float]]]]:
    """The buildings of the map: for each, its outline and its yards, on the plan."""
    document = json.load(gzip.open(MAP))
    found: dict[str, list[list[tuple[float, float]]]] = {}

    def ring(points: list[dict]) -> list[tuple[float, float]]:
        closed = [plan(point["lat"], point["lon"]) for point in points]
        return closed[:-1] if len(closed) > 1 and closed[0] == closed[-1] else closed

    def closing(element: dict, role: str) -> tuple[float, float]:
        last = [member for member in element["members"] if member.get("role") == role][0]["geometry"][-1]
        return last["lat"], last["lon"]

    for element in document["elements"]:
        tags = element.get("tags") or {}
        if "building" not in tags and tags.get("man_made") != "tower":
            continue
        if element["type"] == "way" and len(element.get("geometry", [])) >= 4:
            found[f"way/{element['id']}"] = [ring(element["geometry"])]
        elif element["type"] == "relation":
            outer = [ring(member["geometry"]) for member in element.get("members", []) if member.get("role") == "outer" and len(member.get("geometry", [])) >= 4]
            inner = [ring(member["geometry"]) for member in element.get("members", []) if member.get("role") == "inner" and len(member.get("geometry", [])) >= 4]
            # A relation of one closed outline (nearly all of them): the others are left to the rules.
            if len(outer) == 1 and element["members"] and math.dist(outer[0][0], plan(*closing(element, "outer"))) < 0.01:
                found[f"relation/{element['id']}"] = [outer[0], *inner]
    return found


def bodies(path: pathlib.Path) -> list[list[list[tuple[float, float]]]]:
    """The bodies the game cuts the buildings into (`rimini-tools above`): outline and yards of each."""
    listed = json.loads(path.read_text(encoding="utf-8"))
    return [[[plan(lat, lon) for lat, lon in ring] for ring in [body["contorno"], *body.get("cortili", [])]] for body in listed["edifici"]]


# The names `rimini-tools above` gives the shapes that are written by hand.
SHAPES = {"flat": "piano", "skillion": "falda", "gabled": "due_falde", "hipped": "padiglione"}


def written(path: pathlib.Path) -> list[str]:
    """The shape somebody wrote for the roof of each body (empty where nobody did, or where it is the measure)."""
    listed = json.loads(path.read_text(encoding="utf-8"))
    return ["" if body.get("tetto_misurato") else SHAPES.get(body.get("tetto", ""), "") for body in listed["edifici"]]


def middle_and_area(rings: list[list[tuple[float, float]]]) -> dict:
    """The middle of an outline on the plan, and its area without the yards."""

    def measure(ring: list[tuple[float, float]]) -> tuple[float, float, float]:
        twice = east = north = 0.0
        for (x1, y1), (x2, y2) in zip(ring, ring[1:] + ring[:1]):
            cross = x1 * y2 - x2 * y1
            twice, east, north = twice + cross, east + (x1 + x2) * cross, north + (y1 + y2) * cross
        return abs(twice) / 2.0, east / (3.0 * twice), north / (3.0 * twice)

    area, east, north = measure(rings[0])
    return {"centro": (east, north), "area": area - sum(measure(ring)[0] for ring in rings[1:])}


def unused(told: dict, built: list[tuple]) -> str | None:
    """Why the game cannot use a roof it is told, if it cannot (the same rule as `crates/osm/src/roofs.rs`)."""
    here = plan(*told["centro"])
    same = [(math.dist(here, middle), shape) for middle, area, shape in built if math.dist(here, middle) <= 1.5 and abs(area - told["area"]) <= 0.1 * area]
    if not same:
        return "nel gioco questo contorno è ridisegnato o diviso in corpi"
    shape = min(same)[1]
    return "la forma è scritta a mano, vista da terra" if shape and shape != told["forma"] else None


def main() -> None:
    arguments = sys.argv[1:]
    out = pathlib.Path(arguments[arguments.index("--uscita") + 1]) if "--uscita" in arguments else OUT
    survey = Survey()
    whole = outlines()
    path = pathlib.Path(arguments[arguments.index("--corpi") + 1]) if "--corpi" in arguments else None
    parts = bodies(path) if path else []
    roofs: dict[str, list[dict]] = {}
    for key in sorted(whole):
        told = roof(survey, whole[key])
        if told is not None:
            roofs[key] = [told]
    if parts:
        # Each body goes with the building of the map its middle falls in; one that is the whole
        # building is there already.
        for rings in parts:
            told = roof(survey, rings)
            if told is None:
                continue
            lat, lon = told["centro"]
            east, north = plan(lat, lon)
            for key in sorted(whole):
                xs, ys = [point[0] for point in whole[key][0]], [point[1] for point in whole[key][0]]
                if not (min(xs) <= east <= max(xs) and min(ys) <= north <= max(ys)):
                    continue
                if within(whole[key], numpy.array([east]), numpy.array([north]))[0]:
                    first = roofs.get(key, [])
                    if not any(math.dist(plan(*other["centro"]), (east, north)) < 0.5 for other in first):
                        roofs.setdefault(key, []).append(told)
                    break
    for key, east, north, why in CONTRADICTED:
        for told in roofs.get(key, []):
            if told["misurato"] and math.dist(plan(*told["centro"]), (east, north)) < 3.0:
                told.update({"misurato": False, "perché": f"smentito dalla fotografia: {why}"})
    if parts:
        # What nobody will use is said here, not discovered by the game: an outline that the game
        # draws again or cuts into bodies, and a roof whose shape somebody wrote by hand.
        built = [(told["centro"], told["area"], shape) for told, shape in ((middle_and_area(rings), shape) for rings, shape in zip(parts, written(path)))]
        for told in (told for listed in roofs.values() for told in listed if told["misurato"]):
            why = unused(told, built)
            if why:
                told.update({"misurato": False, "perché": why})
    believed = sum(1 for listed in roofs.values() for told in listed if told["misurato"])
    count = sum(len(listed) for listed in roofs.values())
    body = {
        "fonte": survey.source,
        "prodotto": "forma dei tetti ricavata dalle altezze misurate dall'alto (scripts/tetti_dal_laser.py): per ogni edificio di OpenStreetMap, e per ogni corpo in cui il gioco lo divide, forma, colmo, pendenza, quote sul suolo e scarto",
        "modelli": survey.models,
        "licenza": survey.licence,
        "altezze_scaricate": survey.taken,
        "tetti": roofs,
    }
    with gzip.GzipFile(out, "wb", mtime=0) as packed:
        packed.write(json.dumps(body, ensure_ascii=False, separators=(",", ":"), sort_keys=True).encode("utf-8"))
    shapes: dict[str, int] = {}
    for listed in roofs.values():
        for told in listed:
            if told["misurato"]:
                shapes[told["forma"]] = shapes.get(told["forma"], 0) + 1
    print(f"{count} tetti guardati su {len(roofs)} edifici della mappa, {believed} misurati: {', '.join(f'{name} {many}' for name, many in sorted(shapes.items()))}")
    print(f"salvato {out} ({out.stat().st_size} byte)")


if __name__ == "__main__":
    main()
