#!/usr/bin/env python3
"""Dalle particelle del catasto alle case dentro gli isolati, senza scriverle a mano.

La mappa disegna un isolato come un edificio solo; il catasto (`data/catasto/<riquadro>.json.gz`,
vedi `scripts/catasto.py`) ne disegna le particelle. Dove una particella prende un tratto del muro
di strada di un isolato, quel tratto è il fronte di una casa: lo script lo scrive nell'elenco `case`
dell'isolato in `data/osm/correzioni.json` (i due capi `da` e `a`, e `profonda`: quanto la
particella va indietro dal fronte), con la nota di quale particella è. Niente piani, colori o
finestre: quelli restano a chi guarda una fotografia; l'altezza la dà il rilievo della Regione.

Che cosa è misurato e che cosa no: il confine fra una casa e l'altra è quello del catasto,
riportato sul muro della mappa (le due carte qui differiscono di circa un metro: lo script misura
lo scarto isolato per isolato e lo scrive nella nota); il muro di fondo è una retta parallela al
fronte, alla profondità della particella a metà fronte.

Non tocca le case scritte a mano (quelle senza `_catasto`) e non scrive sul loro terreno; rifà
da capo le proprie a ogni giro (quelle delle particelle del riquadro: le case che un isolato lungo
ha avuto da un altro riquadro restano). Lascia stare ciò che il catasto non divide: gli edifici che la
mappa o le correzioni descrivono da soli (un nome, un'altezza, una facciata), gli isolati con una
particella sola, e le particelle che prendono più di 30 m di fronte in un tratto solo.

Uso:  python3 scripts/case_dal_catasto.py <riquadro> [--prova] [--anche-a-mano]
      --prova: dice e non scrive.  --anche-a-mano: divide anche gli isolati che nelle correzioni
      hanno già note o case scritte a mano (senza, quelli sono di chi li sta descrivendo).
      python3 scripts/case_dal_catasto.py --togli "way/1 casa 3" "relation/2 casa 1" ...
      toglie le case dal catasto che il rapporto d'importazione dice scartate (`rimini-tools check`).
"""

from __future__ import annotations

import gzip
import json
import math
import pathlib
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
CORRECTIONS = ROOT / "data" / "osm" / "correzioni.json"
MAP = ROOT / "data" / "osm" / "centro-storico.osm.json.gz"
# The parcels whose house the reader of the map refused once: not proposed again.
REFUSED = ROOT / "data" / "catasto" / "scartate.json"
# How far apart the wall is looked at, and how far behind it, in metres.
STEP, BEHIND = 0.25, 0.9
# The narrowest front a house has, and the longest one a parcel may take and still be one house.
NARROWEST, LONGEST = 3.0, 30.0
# Where the wall turns more than this it goes round a corner (the cosine of the turn).
CORNER = 0.8
# The shallowest and the deepest a house goes, as the reader of the map accepts them.
DEPTH = (3.0, 40.0)
# A front is kept clear of the corners of its block and of the fronts written by hand.
CLEAR = 0.2
# What the map calls a building nobody said more about: only those are divided.
PLAIN = ("yes", "residential", "apartments", "house", "terrace", "commercial", "retail")
# Words that say an element is one building with a shape of its own: it is left whole.
OWN = ("name", "amenity", "historic", "tourism", "height", "building:levels", "front:arcade", "man_made")


def inside(point: tuple[float, float], ring: list[tuple[float, float]]) -> bool:
    x, y = point
    within = False
    for (x1, y1), (x2, y2) in zip(ring, ring[1:] + ring[:1]):
        if (y1 > y) != (y2 > y) and x < (x2 - x1) * (y - y1) / (y2 - y1) + x1:
            within = not within
    return within


def area(ring: list[tuple[float, float]]) -> float:
    return sum(x1 * y2 - x2 * y1 for (x1, y1), (x2, y2) in zip(ring, ring[1:] + ring[:1])) / 2


def stitched(pieces: list[list[tuple[float, float]]]) -> list[list[tuple[float, float]]]:
    """Closed rings out of the pieces a relation gives its outline in."""
    rings, left = [], [piece[:] for piece in pieces if len(piece) >= 2]
    while left:
        ring = left.pop(0)
        while math.dist(ring[0], ring[-1]) > 0.05:
            for index, piece in enumerate(left):
                if math.dist(piece[0], ring[-1]) < 0.05:
                    ring += left.pop(index)[1:]
                    break
                if math.dist(piece[-1], ring[-1]) < 0.05:
                    ring += left.pop(index)[-2::-1]
                    break
            else:
                break
        if len(ring) >= 4 and math.dist(ring[0], ring[-1]) <= 0.05:
            rings.append(ring[:-1])
    return rings


class Plan:
    """Metres east and north of the middle of the box: good enough over a few hundred metres."""

    def __init__(self, box: dict) -> None:
        self.lat0, self.lon0 = (box["sud"] + box["nord"]) / 2, (box["ovest"] + box["est"]) / 2
        self.east = 111_320.0 * math.cos(math.radians(self.lat0))

    def to(self, lat: float, lon: float) -> tuple[float, float]:
        return ((lon - self.lon0) * self.east, (lat - self.lat0) * 110_950.0)

    def back(self, point: tuple[float, float]) -> list[float]:
        return [round(self.lat0 + point[1] / 110_950.0, 7), round(self.lon0 + point[0] / self.east, 7)]


def blocks_of(plan: Plan, box: dict) -> dict[str, list[list[tuple[float, float]]]]:
    """The outer rings of the buildings of the map that lie in the box, counter-clockwise."""
    with gzip.open(MAP) as packed:
        elements = json.load(packed)["elements"]
    found = {}
    for element in elements:
        tags = element.get("tags", {})
        if tags.get("building") not in PLAIN or element["type"] not in ("way", "relation") or any(word in tags for word in OWN):
            continue
        if element["type"] == "way":
            pieces = [[plan.to(point["lat"], point["lon"]) for point in element.get("geometry", []) if point]]
        else:
            pieces = [[plan.to(point["lat"], point["lon"]) for point in member["geometry"] if point] for member in element.get("members", []) if member.get("role") == "outer" and member.get("geometry")]
        rings = []
        for ring in stitched(pieces):
            # A block with a corner in the box: only its walls inside the box find a parcel.
            corners = [plan.back(point) for point in ring]
            if any(box["sud"] <= lat <= box["nord"] and box["ovest"] <= lon <= box["est"] for lat, lon in corners):
                rings.append(ring if area(ring) > 0 else ring[::-1])
        if rings:
            found[f"{element['type']}/{element['id']}"] = rings
    return found


def walls_of(ring: list[tuple[float, float]]) -> list[list[tuple[tuple[float, float], tuple[float, float]]]]:
    """The straight stretches of an outline: a new one starts wherever the wall turns a corner."""
    count = len(ring)
    turns = []
    for index in range(count):
        before, here, after = ring[index - 1], ring[index], ring[(index + 1) % count]
        a = (here[0] - before[0], here[1] - before[1])
        b = (after[0] - here[0], after[1] - here[1])
        la, lb = math.hypot(*a), math.hypot(*b)
        turns.append(la < 1e-6 or lb < 1e-6 or (a[0] * b[0] + a[1] * b[1]) / (la * lb) < CORNER)
    start = next((index for index, turn in enumerate(turns) if turn), 0)
    walls, wall = [], []
    for step in range(count):
        index = (start + step) % count
        if turns[index] and wall:
            walls.append(wall)
            wall = []
        wall.append((ring[index], ring[(index + 1) % count]))
    if wall:
        walls.append(wall)
    return walls


def along(wall: list, distance: float) -> tuple[tuple[float, float], tuple[float, float]]:
    """The point `distance` metres along a wall, and the unit direction into the block there."""
    for a, b in wall:
        side = math.dist(a, b)
        if distance <= side or (a, b) == wall[-1]:
            share = min(max(distance / max(side, 1e-6), 0.0), 1.0)
            direction = ((b[0] - a[0]) / max(side, 1e-6), (b[1] - a[1]) / max(side, 1e-6))
            return ((a[0] + (b[0] - a[0]) * share, a[1] + (b[1] - a[1]) * share), (-direction[1], direction[0]))
        distance -= side
    raise ValueError("an empty wall")


def ground_of(start: tuple[float, float], end: tuple[float, float], depth: float, ring: list) -> list[tuple[float, float]]:
    """The ground behind a front, as the reader of the map takes it: a rectangle, a little wider."""
    width = max(math.dist(start, end), 1e-6)
    direction = ((end[0] - start[0]) / width, (end[1] - start[1]) / width)
    inwards = (-direction[1], direction[0])
    middle = ((start[0] + end[0]) / 2, (start[1] + end[1]) / 2)
    if not inside((middle[0] + inwards[0], middle[1] + inwards[1]), ring):
        inwards = (direction[1], -direction[0])
    a = (start[0] - direction[0] * 0.4 - inwards[0] * 2.5, start[1] - direction[1] * 0.4 - inwards[1] * 2.5)
    b = (end[0] + direction[0] * 0.4 - inwards[0] * 2.5, end[1] + direction[1] * 0.4 - inwards[1] * 2.5)
    return [a, b, (b[0] + inwards[0] * (depth + 2.9), b[1] + inwards[1] * (depth + 2.9)), (a[0] + inwards[0] * (depth + 2.9), a[1] + inwards[1] * (depth + 2.9))]


# The parcels left whole because one of their fronts is longer than a house's.
TOO_LONG: set[str] = set()


def houses_on(ring: list, parcels: dict, taken: list) -> list[dict]:
    """The fronts the parcels take on the walls of one outline, clear of the houses written by hand."""
    proposed = []
    for wall in walls_of(ring):
        length = sum(math.dist(a, b) for a, b in wall)
        runs, current = [], None
        steps = int(length / STEP)
        for step in range(steps + 1):
            at = min(step * STEP, length)
            point, inwards = along(wall, at)
            behind = (point[0] + inwards[0] * BEHIND, point[1] + inwards[1] * BEHIND)
            free = not any(inside(behind, ground) for ground in taken)
            owner = next((name for name, rings in parcels.items() if inside(behind, rings[0]) and not any(inside(behind, hole) for hole in rings[1:])), None) if free else None
            if current and current[0] == owner:
                current[2] = at
            else:
                current = [owner, at, at]
                runs.append(current)
        for owner, start, end in runs:
            start, end = max(start, CLEAR), min(end, length - CLEAR)
            if owner is not None and end - start > LONGEST:
                TOO_LONG.add(owner)
            if owner is None or not NARROWEST <= end - start <= LONGEST:
                continue
            middle, inwards = along(wall, (start + end) / 2)
            depth = BEHIND
            while depth < DEPTH[1] and inside((middle[0] + inwards[0] * (depth + 0.5), middle[1] + inwards[1] * (depth + 0.5)), ring) and inside((middle[0] + inwards[0] * (depth + 0.5), middle[1] + inwards[1] * (depth + 0.5)), parcels[owner][0]):
                depth += 0.5
            if depth < DEPTH[0]:
                continue
            proposed.append({"parcel": owner, "from": along(wall, start)[0], "to": along(wall, end)[0], "width": end - start, "depth": round(depth, 1)})
    # One house a parcel: its longest front. Its other fronts (a corner parcel) come with its ground.
    best: dict[str, dict] = {}
    for house in proposed:
        if house["parcel"] not in best or house["width"] > best[house["parcel"]]["width"]:
            best[house["parcel"]] = house
    # The widest first; one whose doorstep is on the ground of a house before it has no place.
    standing, grounds = [], list(taken)
    for house in sorted(best.values(), key=lambda house: -house["width"]):
        middle = ((house["from"][0] + house["to"][0]) / 2, (house["from"][1] + house["to"][1]) / 2)
        ground = ground_of(house["from"], house["to"], house["depth"], ring)
        centre = (sum(x for x, _ in ground) / 4, sum(y for _, y in ground) / 4)
        doorstep = (middle[0] + (centre[0] - middle[0]) * 0.1, middle[1] + (centre[1] - middle[1]) * 0.1)
        if any(inside(doorstep, other) for other in grounds):
            continue
        standing.append(house)
        grounds.append(ground)
    return standing


def offset_of(ring: list, parcels: dict) -> float:
    """How far the corners of an outline are, on average, from the nearest corner of a parcel."""
    corners = [point for rings in parcels.values() for point in rings[0]]
    if not corners:
        return float("nan")
    near = sorted(min(math.dist(point, corner) for corner in corners) for point in ring)
    return near[len(near) // 2]


def removed(refused: list[str]) -> None:
    """Takes out the houses of ours the reader of the map refused: `way/1 casa 3`, as its report says."""
    corrections = json.loads(CORRECTIONS.read_text(encoding="utf-8"))
    gone = set(json.loads(REFUSED.read_text(encoding="utf-8"))) if REFUSED.exists() else set()
    places: dict[str, list[int]] = {}
    for word in refused:
        label, _, number = word.partition(" casa ")
        places.setdefault(label.strip(), []).append(int(number))
    for label, numbers in places.items():
        houses = corrections.get(label, {}).get("case", [])
        for number in sorted(numbers, reverse=True):
            if 0 < number <= len(houses) and "_catasto" in houses[number - 1]:
                print(f"tolta: {label} casa {number} ({houses[number - 1]['_catasto']})")
                gone.add(f"{label} {houses[number - 1]['_catasto']}")
                del houses[number - 1]
            else:
                print(f"non tolta (non è una casa dal catasto): {label} casa {number}")
        ours = all(word in ("_cosa", "case") for word in corrections.get(label, {}))
        if label in corrections and ours and len(houses) < 2:
            del corrections[label]
    CORRECTIONS.write_text(json.dumps(corrections, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    REFUSED.write_text(json.dumps(sorted(gone), ensure_ascii=False, indent=1) + "\n", encoding="utf-8")


def main() -> None:
    if "--togli" in sys.argv:
        removed(sys.argv[sys.argv.index("--togli") + 1 :])
        return
    names = [word for word in sys.argv[1:] if not word.startswith("--")]
    if len(names) != 1:
        sys.exit(__doc__)
    trial = "--prova" in sys.argv
    with gzip.open(ROOT / "data" / "catasto" / f"{names[0]}.json.gz") as packed:
        cadastre = json.load(packed)
    plan = Plan(cadastre)
    parcels = {}
    for parcel in cadastre["particelle"]:
        short = parcel["id"].split("PLA.")[-1]
        # Streets and water are parcels too: they are no house.
        if any(word in short for word in ("STRADA", "ACQUA")):
            continue
        outer = [ring for ring in parcel["anelli"] if not ring["buco"]]
        holes = [ring for ring in parcel["anelli"] if ring["buco"]]
        if len(outer) != 1:
            continue
        parcels[short] = [[plan.to(lat, lon) for lat, lon in ring["punti"][:-1]] for ring in outer + holes]
    raw = CORRECTIONS.read_text(encoding="utf-8")
    corrections = json.loads(raw)
    written, skipped, with_hand = 0, [], "--anche-a-mano" in sys.argv
    gone = set(json.loads(REFUSED.read_text(encoding="utf-8"))) if REFUSED.exists() else set()
    for label, rings in blocks_of(plan, cadastre).items():
        entry = corrections.get(label, {})
        by_hand = [house for house in entry.get("case", []) if "_catasto" not in house]
        if any(word in entry for word in OWN) or any(word.startswith("front:") for word in entry):
            continue
        # A block somebody is describing by hand is theirs, unless told otherwise.
        ours_alone = all(word in ("_cosa", "case") for word in entry) and not by_hand
        if entry and not ours_alone and not with_hand:
            skipped.append(label)
            continue
        # The houses of ours that came from another box (a long block runs through several):
        # they stay, like those written by hand.
        elsewhere = [house for house in entry.get("case", []) if "_catasto" in house and house["_catasto"] not in parcels]
        ours = []
        for ring in rings:
            # The ground of the houses that stay: no front of ours on any of their walls.
            taken = [ground_of(plan.to(*house["da"]), plan.to(*house["a"]), float(house.get("profonda", 12.0)), ring) for house in by_hand + elsewhere]
            apart = offset_of(ring, parcels)
            for house in houses_on(ring, parcels, taken):
                if f"{label} {house['parcel']}" in gone:
                    continue
                sheet, number = house["parcel"].split(".")[0].split("_")[-1], house["parcel"].split(".")[-1]
                ours.append(
                    {
                        "_catasto": house["parcel"],
                        "_nota": f"Confine dal catasto: foglio {sheet.rstrip('0').lstrip('0') or sheet}, particella {number} (Agenzia delle Entrate, cartografia catastale, CC BY 4.0, {cadastre['scaricato'][:10]}). Fronte di {house['width']:.1f} m e profondità ricavati in automatico (scripts/case_dal_catasto.py) riportando la particella sul muro della mappa; fra gli spigoli della mappa e quelli del catasto qui c'è uno scarto mediano di {apart:.1f} m. Nessuna descrizione: altezza dal rilievo della Regione, colori e finestre a sorte finché qualcuno non la guarda.",
                        "da": plan.back(house["from"]),
                        "a": plan.back(house["to"]),
                        "profonda": house["depth"],
                    }
                )
        # One parcel alone on a block nobody described divides nothing.
        if len(ours) + len(by_hand) + len(elsewhere) < 2:
            ours = []
        if not ours and not any("_catasto" in house for house in entry.get("case", [])):
            continue
        print(f"{label}: {len(by_hand)} case scritte a mano, {len(ours)} dal catasto" + "".join(f"\n    {house['_catasto']}: fronte {math.dist(plan.to(*house['da']), plan.to(*house['a'])):.1f} m, profonda {house['profonda']} m" for house in ours))
        written += len(ours)
        entry = corrections.setdefault(label, {"_cosa": "Isolato diviso nelle sue case dal catasto"})
        entry["case"] = by_hand + elsewhere + ours
        if not entry["case"]:
            del entry["case"]
    print(f"{written} case dal catasto in tutto; {len(TOO_LONG)} particelle con un fronte oltre i {LONGEST:.0f} m lasciate intere ({', '.join(sorted(TOO_LONG))})")
    if skipped:
        print(f"isolati lasciati stare perché già descritti a mano nelle correzioni (per dividerli lo stesso: --anche-a-mano): {', '.join(skipped)}")
    if not trial:
        CORRECTIONS.write_text(json.dumps(corrections, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")


if __name__ == "__main__":
    main()
