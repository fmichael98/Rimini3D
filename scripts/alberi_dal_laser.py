#!/usr/bin/env python3
"""Misura gli alberi col laser nazionale a 1 m, dove c'è, e aggiunge quelli che il modello a 2 m non vedeva.

`scripts/alberi_regione.py` ha trovato gli alberi sul modello delle superfici del 2008 a 2 m, che non
distingue un albero dalla sbavatura di un tetto e fa di tre chiome una. Il laser vede ogni chioma, e la
riconosce: attraverso i rami la luce passa (il primo ritorno è in cima, l'ultimo a terra), attraverso un
tetto no (`data/regione/fronde.json.gz`, scritto da `scripts/laser_nazionale.py`).

**Il rilievo è del 2008, la città è di oggi.** Quindi:

* un albero che c'era già nell'elenco prende altezza e chioma dal laser: `_misura: "laser 2008"` (da allora
  può essere cresciuto);
  Sotto una chioma sola con più alberi dell'elenco, tutti ne prendono l'altezza e tengono la loro larghezza;
* uno che qualcuno ha visto e scritto a mano sull'ortofoto di oggi resta com'è scritto;
* uno che l'elenco ha e il laser non vede resta se oggi si vede (verde nell'ortofoto 2023-24, o guardato a
  20 cm): è più giovane del rilievo, `_misura: "stima: più giovane del laser 2008"`. Se nessuno lo ha mai
  visto se non il modello a 2 m, era una sbavatura, e si toglie;
* una chioma del laser che l'elenco non ha si aggiunge solo fuori dai riquadri già guardati albero per
  albero, e solo se oggi lì può esserci ancora: non in mezzo a una carreggiata della carta di oggi (DBTR),
  non dove il suolo è cambiato, non dove l'ortofoto mostra un tetto o un lastricato chiaro. `_oggi` dice se
  si vede (`"verde nell'ortofoto"`) o se non si può dire (`"non si può dire: era in foglia nel 2008"`: nel
  volo del 2023-24 gli alberi sono spogli).

Legge e riscrive `data/osm/alberi.json`. Va lanciato **dopo** `alberi_regione.py`, e quello sulle altezze di
prima del laser:

    git show ef5728a:data/regione/altezze.json.gz > target/altezze-regione.json.gz
    python3 scripts/alberi_regione.py --altezze target/altezze-regione.json.gz
    python3 scripts/alberi_dal_laser.py

Servono numpy, Pillow e scipy. Stessi dati, stesso file.
"""

from __future__ import annotations

import collections
import gzip
import json
import math
import sys

import numpy as np
from scipy import ndimage as ndi

import alberi_regione as alberi
import laser_nazionale as laser

DBTR = alberi.REGION / "dbtr-suolo.json.gz"
# The share of the cells of a crown the light must go through: a roof, a shed, a bus let none through.
LEAFY = 0.3
# The smallest crown measured, in m².
SMALLEST = 8.0
# A tree of the list and a crown of the laser are the same within this many metres, or this part of the crown.
SAME, SAME_PART = 3.0, 0.45
# A trunk this far inside a carriageway of today, in metres, is not there any more.
IN_THE_ROAD = 2.0
# Where nobody looked at the photograph, a crown is a tree of today only if it stands free on this part of its
# sides, or in a park of the map; and if the photograph does not show this much of it as roof or pale paving.
FREE, BUILT = 0.5, 0.5
# A row is looked at every so many metres, so many cells around its line; it stood there in 2008 if this part of
# what is seen is as high as a tree.
ROW_STEP, ROW_REACH, ROW_STANDS = 6.0, 2, 0.6
MEASURED, SHARED, YOUNGER = "laser 2008", "laser 2008: l'altezza; la chioma è di più alberi insieme", "stima: più giovane del laser 2008"
BY_HAND = "a mano, sull'ortofoto 2023-24"
GREEN_TODAY, UNKNOWN_TODAY = "verde nell'ortofoto 2023-24", "non si può dire: l'ortofoto 2023-24 è senza foglie"


def told_by_the_laser(shape: tuple[int, int]) -> tuple[np.ndarray, np.ndarray]:
    """Where the light of the laser went through, and where the ground has changed since."""
    with gzip.open(laser.LEAVES) as packed:
        told = json.load(packed)
    both = (told["attraversate_a_tratti"], told["suolo_cambiato_a_tratti"])
    through, moved = (np.repeat(np.array(runs[0::2], dtype=bool), np.array(runs[1::2])).reshape(shape) for runs in both)
    return through, moved


def carriageways(grid: alberi.Grid) -> np.ndarray:
    """The roadways of today, from the topographic map of the Region, less a strip along their edges: a crown
    may lean over the road, a trunk does not stand in it."""
    with gzip.open(DBTR) as packed:
        layers = json.load(packed)["strati"]
    shapes = [
        {"type": "way", "tags": {}, "geometry": [{"lat": lat, "lon": lon} for lat, lon in line["punti"]]}
        for name, layer in layers.items()
        if name.startswith("ACS_")
        for thing in layer["oggetti"]
        for line in thing.get("linee", [])
        if line.get("chiusa")
    ]
    road = alberi.drawn(grid, shapes, lambda tags: True)
    cell = (grid.north - grid.south) * alberi.NORTH / grid.rows
    return ndi.distance_transform_edt(road, sampling=cell) > IN_THE_ROAD


def near(crowns: list[dict], place: tuple[float, float], reach: float) -> dict | None:
    """The nearest crown not taken yet, if it is near enough."""
    best, closest = None, math.inf
    for crown in crowns:
        if crown.get("taken") or abs(crown["place"][0] - place[0]) > 2e-4:
            continue
        apart = alberi.metres_between(place, crown["place"])
        if apart < closest and apart <= max(reach, SAME_PART * crown["crown"]):
            best, closest = crown, apart
    return best


def under_a_crown(crowns: list[dict], place: tuple[float, float]) -> dict | None:
    """The crown a place is under, though another tree has it already."""
    over = [crown for crown in crowns if abs(crown["place"][0] - place[0]) < 2e-4 and alberi.metres_between(place, crown["place"]) <= crown["crown"] / 2.0]
    return min(over, key=lambda crown: alberi.metres_between(place, crown["place"])) if over else None


def along_the_line(grid: alberi.Grid, line: list[tuple[float, float]]) -> list[float]:
    """The highest thing within a crown's reach of a row, every few metres along it."""
    heights = np.nan_to_num(grid.cells)
    tops = []
    for (lat, lon), (to_lat, to_lon) in zip(line, line[1:]):
        steps = max(1, round(alberi.metres_between((lat, lon), (to_lat, to_lon)) / ROW_STEP))
        for step in range(steps):
            part = (step + 0.5) / steps
            row, column = (int(value) for value in grid.at(lat + (to_lat - lat) * part, lon + (to_lon - lon) * part))
            patch = heights[max(0, row - ROW_REACH) : row + ROW_REACH + 1, max(0, column - ROW_REACH) : column + ROW_REACH + 1]
            tops.append(float(patch.max()) if patch.size else 0.0)
    return tops


def measured(tree: dict, crown: dict) -> None:
    """Gives a tree what the laser measured of it."""
    tree["height"], tree["diameter_crown"] = round(crown["height"], 1), round(crown["crown"], 1)
    if tree.get("_forma") == "dalla sagoma" and tree.get("leaf_cycle") == "evergreen":
        tree["form"] = alberi.habit(crown["height"], crown["crown"])
    tree["_misura"] = MEASURED


def main() -> None:
    with gzip.open(alberi.OSM) as packed:
        elements = json.load(packed)["elements"]
    grid, which, models = alberi.heights()
    national = next((index for index, model in enumerate(models) if model.get("nome") == laser.NAME), None)
    if national is None:
        sys.exit("nelle altezze il laser nazionale non c'è: prima scripts/laser_nazionale.py")
    here = which == national
    points = [element for element in elements if element["type"] == "node"]
    window = (min(node["lat"] for node in points), min(node["lon"] for node in points), max(node["lat"] for node in points), max(node["lon"] for node in points))
    blocked = alberi.no_trees_here(grid, elements, window)
    olive, built, rough, fine = alberi.seen_from_above(grid, alberi.photographs())
    found, owner = alberi.crowns(grid, blocked, (olive, built, rough))
    leafy, changed = told_by_the_laser(grid.cells.shape)
    through = ndi.mean(leafy, owner, index=np.arange(owner.max() + 1))
    _, green = alberi.open_ground(grid, elements)
    road = carriageways(grid)
    crowns = []
    for crown in found:
        row, column = crown["row"], crown["column"]
        if not here[row, column] or through[crown["number"]] < LEAFY or math.pi * crown["crown"] ** 2 / 4.0 < SMALLEST:
            continue
        crowns.append({**crown, "place": tuple(float(value) for value in grid.place(row, column)), "evergreen": alberi.evergreen(crown)})

    def on_laser(place: tuple[float, float]) -> bool:
        row, column = grid.at(*place)
        return 0 <= row < grid.rows and 0 <= column < grid.columns and bool(here[int(row), int(column)])

    known = json.loads(alberi.OUT.read_text(encoding="utf-8"))
    tally: collections.Counter = collections.Counter()
    changes: list[tuple[float, float]] = []
    by_hand: list[float] = []
    # The trees of the map, and its rows.
    by_label = {f"{element['type']}/{element['id']}": element for element in elements}
    for element in points:
        if element.get("tags", {}).get("natural") != "tree" or not on_laser((element["lat"], element["lon"])):
            continue
        crown = near(crowns, (element["lat"], element["lon"]), alberi.NEAR)
        label = f"node/{element['id']}"
        if crown is None:
            tally["della mappa, senza chioma nel 2008"] += 1
            continue
        crown["taken"] = True
        measured(known["misure"].setdefault(label, {}), crown)
        tally["della mappa, misurati"] += 1
    # The trees somebody looked for, or the coarse model found.
    kept = []
    for tree in known["alberi"]:
        place = (tree["lat"], tree["lon"])
        if not on_laser(place) or tree.get("_come") == "censimento":
            kept.append(tree)
            continue
        # An evergreen stands where the photograph shows it, which leans: the crown may be a little further.
        crown = near(crowns, place, alberi.SHIFT if tree.get("leaf_cycle") == "evergreen" else SAME)
        if tree.get("_come"):
            # Somebody saw it on the photograph of today and wrote what it is: that stays. Only a height
            # nobody could read is taken from the laser.
            if crown is not None:
                crown["taken"] = True
                if "height" in tree:
                    by_hand.append(crown["height"] - tree["height"])
                else:
                    tree["height"] = round(crown["height"], 1)
            tree["_misura"] = BY_HAND
            tally["dell'elenco, scritti a mano: lasciati come sono"] += 1
        elif crown is not None:
            crown["taken"] = True
            if "height" in tree:
                changes.append((crown["height"] - tree["height"], crown["crown"] - tree.get("diameter_crown", crown["crown"])))
            measured(tree, crown)
            tally["dell'elenco, misurati"] += 1
        elif (over := under_a_crown(crowns, place)) is not None:
            # A tree of a clump: the laser sees one crown where somebody saw two.
            tree["height"] = round(over["height"], 1)
            tree["_misura"] = SHARED
            tally["dell'elenco, misurati sotto una chioma di più alberi"] += 1
        elif tree.get("_guardato") or tree.get("leaf_cycle") == "evergreen":
            tree["_misura"] = YOUNGER
            tally["dell'elenco, visti oggi e non nel 2008"] += 1
        else:
            tally["dell'elenco, tolti: li vedeva solo il modello a 2 m"] += 1
            continue
        kept.append(tree)
    # The rows take the middle height of the crowns along them.
    for label, said in known["misure"].items():
        element = by_label.get(label)
        if not label.startswith("way/") or element is None:
            continue
        line = [(point["lat"], point["lon"]) for point in element.get("geometry", []) if point]
        along = [crown for crown in crowns if not crown.get("taken") and alberi.to_line(crown["place"], line) <= min(max(alberi.NEAR, 0.5 * crown["crown"] + 2.5), 8.0)]
        for crown in along:
            crown["taken"] = True
        if not line or not all(on_laser(place) for place in line):
            continue
        # The crowns left over may be those of the clump next to it: the row is as high as what stands on its
        # own line, and only if it stood there in 2008.
        tops = [top for top in along_the_line(grid, line) if top >= alberi.LOWEST]
        if len(tops) >= ROW_STANDS * len(along_the_line(grid, line)):
            said["height"], said["_misura"] = round(float(np.median(tops)), 1), MEASURED
            tally["filari della mappa, misurati"] += 1
        else:
            said["_misura"] = YOUNGER
            tally["filari della mappa, più giovani del laser"] += 1
    # The crowns the list does not have.
    seen = json.loads(alberi.SEEN.read_text(encoding="utf-8")) if alberi.SEEN.exists() else {}
    looked = [(box["sud"], box["ovest"], box["nord"], box["est"]) for box in seen.get("guardato", [])]
    removed = [(entry["lat"], entry["lon"]) for entry in seen.get("togli", [])]
    for crown in crowns:
        if crown.get("taken"):
            continue
        row, column = crown["row"], crown["column"]
        lat, lon = crown["place"]
        if any(south <= lat <= north and west <= lon <= east for south, west, north, east in looked) or any(alberi.metres_between((lat, lon), place) < SAME for place in removed):
            tally["del laser, in un posto già guardato: non aggiunti"] += 1
        elif road[row, column] or changed[row, column]:
            tally["del laser, dove oggi c'è una strada o un altro suolo: non aggiunti"] += 1
        elif not crown["evergreen"] and (crown["built"] >= BUILT or not (crown["free"] >= FREE or green[row, column])):
            tally["del laser, che oggi non si possono confermare: non aggiunti"] += 1
        else:
            tree = {"lat": round(lat, 6), "lon": round(lon, 6), **alberi.measures(crown, float(fine[row, column]))}
            if "form" in tree:
                tree["_forma"] = "dalla sagoma"
            tree.update({"_rilievo": MEASURED, "_foto": "20 cm" if fine[row, column] < 0.5 else "1 m", "_misura": MEASURED, "_oggi": GREEN_TODAY if crown["evergreen"] else UNKNOWN_TODAY})
            kept.append(tree)
            tally["del laser, aggiunti"] += 1
            tally[f"  di cui: {tree['_oggi']}"] += 1
    kept.sort(key=lambda tree: (tree["lat"], tree["lon"]))
    known["alberi"] = kept
    known["_laser"] = "Dove il laser nazionale del 2008 (Ministero dell'Ambiente, CC BY 4.0) arriva, altezze e chiome sono sue: `_misura` lo dice albero per albero (scripts/alberi_dal_laser.py)."
    alberi.OUT.write_text(json.dumps(known, ensure_ascii=False, indent=1) + "\n", encoding="utf-8")
    for what, many in tally.items():
        print(f"{what}: {many}")
    if changes:
        up, wide = np.array(changes).T
        print(f"laser meno elenco, sugli stessi alberi: altezza {np.median(up):+.1f} m (quartili {np.percentile(up, 25):+.1f}, {np.percentile(up, 75):+.1f}), chioma {np.median(wide):+.1f} m ({np.percentile(wide, 25):+.1f}, {np.percentile(wide, 75):+.1f})")
    if by_hand:
        print(f"laser meno ciò che è scritto a mano, su {len(by_hand)} alberi: {np.median(by_hand):+.1f} m (quartili {np.percentile(by_hand, 25):+.1f}, {np.percentile(by_hand, 75):+.1f})")
    print(f"alberi nell'elenco: {len(kept)}")


if __name__ == "__main__":
    main()
