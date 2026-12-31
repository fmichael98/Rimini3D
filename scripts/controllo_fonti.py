#!/usr/bin/env python3
"""Le fonti nuove contro la mappa di oggi: quanto tornano, che cosa hanno in più, e dove.

Confronta, senza toccare niente, i dati nuovi già nella repo con ciò che il gioco legge oggi:

* il **database topografico** della Regione (`dbtr-*.json.gz`): edifici, alberi, aree verdi, ponti, contro
  i contorni di OpenStreetMap e gli alberi di `data/osm/alberi.json`;
* la **foglia viva** vista nell'infrarosso (`vegetazione.json.gz`), contro ciò che degli alberi si è dedotto;
* le **rive** ogni mezzo metro (`rive.json.gz`), contro il bordo dell'acqua della mappa;
* gli edifici, i monumenti e i parchi del **Comune** (`data/comune/*.json.gz`), contro mappa, DBTR e catasto.

Stampa i numeri e salva quattro fogli da guardare (`fonti-dbtr.jpg`, `fonti-infrarosso.jpg`, `fonti-rive.jpg`,
`fonti-comune.jpg`) nella cartella data: ponte di Tiberio, porto canale, parco Cervi con l'Arco, stazione.

Uso:  python3 scripts/controllo_fonti.py CARTELLA     (servono numpy, scipy, pillow)
"""

from __future__ import annotations

import gzip
import json
import math
import pathlib
import re
import sys

import numpy as np
from PIL import Image, ImageDraw, ImageFont
from scipy import ndimage as ndi
from scipy.spatial import cKDTree

ROOT = pathlib.Path(__file__).resolve().parent.parent
FONT = ROOT / "assets" / "fonts" / "Lato-Regular.ttf"
REGION, OSM = ROOT / "data" / "regione", ROOT / "data" / "osm"
# Metres for a degree, as everywhere in the project.
NORTH, EAST = 110_950.0, 111_320.0 * math.cos(math.radians(44.0607998))
# South, west, north, east of the four places.
PLACES = {
    "ponte di Tiberio": (44.0623, 12.5621, 44.0648, 12.5656),
    "porto canale": (44.0643, 12.5655, 44.0675, 12.5700),
    "Arco e parco Cervi": (44.0556, 12.5692, 44.0582, 12.5729),
    "stazione": (44.0626, 12.5719, 44.0652, 12.5756),
}
SIDE = 900
# A tree of the database this near a tree the game has is the same tree; along a row of the map, one of the row.
SAME, ROW = 4.0, 5.0
# Water in the terrain: the laser saw its surface between -0.4 and +0.1 m; a quay is higher.
WATER = 0.35


def packed(path: pathlib.Path) -> dict:
    with gzip.open(path, "rt", encoding="utf-8") as file:
        return json.load(file)


class Grid:
    """A raster of the repository: first cell at the north-west corner."""

    def __init__(self, box: dict, cells: np.ndarray) -> None:
        self.box, self.cells = box, cells
        self.rows, self.columns = cells.shape[:2]

    def at(self, lat: float, lon: float) -> tuple[float, float]:
        box = self.box
        return (box["nord"] - lat) / (box["nord"] - box["sud"]) * self.rows, (lon - box["ovest"]) / (box["est"] - box["ovest"]) * self.columns

    def around(self, lat: float, lon: float, reach: float) -> np.ndarray:
        """The cells within `reach` metres of a place."""
        row, column = self.at(lat, lon)
        tall = (self.box["nord"] - self.box["sud"]) * NORTH / self.rows
        wide = (self.box["est"] - self.box["ovest"]) * EAST / self.columns
        top, left = max(0, int(row - reach / tall)), max(0, int(column - reach / wide))
        piece = self.cells[top : int(row + reach / tall) + 1, left : int(column + reach / wide) + 1]
        rows, columns = np.mgrid[top : top + piece.shape[0], left : left + piece.shape[1]]
        return piece[((rows + 0.5 - row) * tall) ** 2 + ((columns + 0.5 - column) * wide) ** 2 <= reach * reach]


def runs(numbers: list[int], rows: int, columns: int) -> np.ndarray:
    pairs = np.array(numbers)
    return np.repeat(pairs[::2], pairs[1::2]).reshape(rows, columns)


def grid_of(name: str, key: str, scale: float) -> Grid:
    data = packed(REGION / name)
    return Grid(data, np.array([np.nan if one is None else one / scale for one in data[key]], dtype=np.float32).reshape(data["righe"], data["colonne"]))


class Map:
    """What the game reads today, and what the new sources say."""

    def __init__(self) -> None:
        self.elements = packed(OSM / "centro-storico.osm.json.gz")["elements"]
        self.trees = json.loads((OSM / "alberi.json").read_text(encoding="utf-8"))["alberi"]
        self.water, self.green, self.ground, self.new = packed(REGION / "dbtr-acque.json.gz"), packed(REGION / "dbtr-verde.json.gz"), packed(REGION / "dbtr-suolo.json.gz"), packed(REGION / "dbtr-volumi.json.gz")
        leaf = packed(REGION / "vegetazione.json.gz")
        self.leaf = Grid(leaf, runs(leaf["a_tratti"], leaf["righe"], leaf["colonne"]))
        self.heights = grid_of("altezze.json.gz", "altezze_dm", 10.0)
        self.banks = grid_of("rive.json.gz", "quote_cm", 100.0)
        whole = json.loads((REGION / "ortofoto.json").read_text(encoding="utf-8"))
        self.photos = [Grid(whole, np.asarray(Image.open(REGION / "ortofoto.jpg").convert("RGB")))]
        for frame in sorted((REGION / "dettagli").glob("verde-*.json")):
            self.photos.insert(0, Grid(json.loads(frame.read_text(encoding="utf-8")), np.asarray(Image.open(frame.with_suffix(".jpg")).convert("RGB"))))

    def lines(self, key: str, *values: str) -> list[list[tuple[float, float]]]:
        """The ways and the outlines of the map with a tag."""
        found = []
        for one in self.elements:
            tag = (one.get("tags") or {}).get(key)
            if tag is None or (values and tag not in values):
                continue
            parts = [one["geometry"]] if one.get("geometry") else [member["geometry"] for member in one.get("members", []) if member.get("geometry")]
            found += [[(point["lat"], point["lon"]) for point in part if point] for part in parts]
        return found

    def shapes(self, data: dict, layer: str) -> list[list[tuple[float, float]]]:
        return [[tuple(point) for point in line["punti"]] for one in data["strati"][layer]["oggetti"] for line in one.get("linee", [])]

    def isolated(self) -> list[tuple[float, float]]:
        return [tuple(one["punto"]) for one in self.green["strati"]["ALB_Albero_isolato"]["oggetti"]]


class Sheet:
    """A place seen from above, as large as `SIDE`, to draw on."""

    def __init__(self, box: tuple[float, float, float, float], under: Grid) -> None:
        self.box = box
        south, west, north, east = box
        self.high = round(SIDE * (north - south) * NORTH / ((east - west) * EAST))
        top, left = under.at(north, west)
        bottom, right = under.at(south, east)
        self.picture = Image.fromarray(under.cells).resize((SIDE, self.high), Image.Resampling.BILINEAR, box=(max(0, left), max(0, top), min(under.columns, right), min(under.rows, bottom)))
        self.pen = ImageDraw.Draw(self.picture)

    def place(self, point: tuple[float, float]) -> tuple[float, float]:
        south, west, north, east = self.box
        return (point[1] - west) / (east - west) * SIDE, (north - point[0]) / (north - south) * self.high

    def lines(self, lines: list, colour: str, width: int = 2) -> None:
        for line in lines:
            points = [self.place(point) for point in line]
            if any(0 <= x < SIDE and 0 <= y < self.high for x, y in points):
                self.pen.line(points, fill=colour, width=width)

    def dots(self, points: list, colour: str, size: int = 6) -> None:
        for point in points:
            x, y = self.place(point)
            if 0 <= x < SIDE and 0 <= y < self.high:
                self.pen.ellipse([x - size, y - size, x + size, y + size], outline=colour, width=3)

    def titled(self, title: str, legend: str = "") -> Image.Image:
        font = ImageFont.truetype(str(FONT), 17)
        self.pen.rectangle([0, 0, SIDE, 52 if legend else 28], fill="#101010")
        self.pen.text((8, 4), title, fill="#ffffff", font=font)
        self.pen.text((8, 28), legend, fill="#c8c8c8", font=font)
        return self.picture


def photo_of(world: Map, box: tuple[float, float, float, float]) -> Grid:
    """The finest photograph that holds a whole place."""
    for photo in world.photos:
        if photo.box["sud"] <= box[0] and photo.box["ovest"] <= box[1] and photo.box["nord"] >= box[2] and photo.box["est"] >= box[3]:
            return photo
    return world.photos[-1]


def together(pictures: list[Image.Image], target: pathlib.Path) -> None:
    rows = [pictures[index : index + 2] for index in range(0, len(pictures), 2)]
    whole = Image.new("RGB", (2 * SIDE + 8, sum(max(one.height for one in row) + 8 for row in rows)), "#ffffff")
    top = 0
    for row in rows:
        for index, one in enumerate(row):
            whole.paste(one, (index * (SIDE + 8), top))
        top += max(one.height for one in row) + 8
    whole.save(target, quality=86)
    print(f"  salvato {target}")


def distance_to(line: list[tuple[float, float]], point: tuple[float, float]) -> float:
    x, y = point[1] * EAST, point[0] * NORTH
    nearest = math.inf
    for (lat1, lon1), (lat2, lon2) in zip(line, line[1:]):
        x1, y1, dx, dy = lon1 * EAST, lat1 * NORTH, (lon2 - lon1) * EAST, (lat2 - lat1) * NORTH
        along = max(0.0, min(1.0, ((x - x1) * dx + (y - y1) * dy) / max(dx * dx + dy * dy, 1e-9)))
        nearest = min(nearest, math.hypot(x - x1 - along * dx, y - y1 - along * dy))
    return nearest


def buildings(world: Map) -> None:
    """The houses of the database against the blocks of the map, cell by cell (1 m)."""
    masks = []
    south, west, north, east = 44.0540, 12.5565, 44.0680, 12.5790
    for lines in (world.lines("building"), world.shapes(world.new, "EDI_Edificio")):
        mask = Image.new("L", (world.heights.columns, world.heights.rows))
        pen = ImageDraw.Draw(mask)
        for line in lines:
            if len(line) > 2:
                pen.polygon([world.heights.at(*point)[::-1] for point in line], fill=1)
        cells = np.asarray(mask) > 0
        top, left = world.heights.at(north, west)
        bottom, right = world.heights.at(south, east)
        masks.append(cells[int(top) : int(bottom), int(left) : int(right)])
    old, new = masks
    print(f"edifici: {len(world.lines('building'))} contorni nella mappa, {len(world.new['strati']['EDI_Edificio']['oggetti'])} nel database, in {len(world.new['strati']['UVL_Unita_volumetrica']['oggetti'])} unità volumetriche")
    print(f"  superficie: {old.sum():,} m2 la mappa, {new.sum():,} il database, in comune {(old & new).sum():,}; solo mappa {(old & ~new).sum():,}, solo database {(new & ~old).sum():,}")


def trees(world: Map) -> dict[str, list[tuple[float, float]]]:
    """The trees the game deduces against the living leaves; the trees of the database against those of the game."""
    kinds: dict[str, list[tuple[float, float]]] = {"confermati": [], "smentiti": [], "ora sempreverdi": []}
    counts: dict[tuple[str, str], int] = {}
    for tree in world.trees:
        alive = float((world.leaf.around(tree["lat"], tree["lon"], max(1.5, 0.4 * tree.get("diameter_crown", 5.0))) > 0).mean())
        cycle = tree.get("leaf_cycle") or "non si sa"
        seen = "verde" if alive > 0.5 else "a metà" if alive > 0.2 else "non verde"
        counts[cycle, seen] = counts.get((cycle, seen), 0) + 1
        here = (tree["lat"], tree["lon"])
        if cycle == "evergreen" and seen != "a metà":
            kinds["confermati" if seen == "verde" else "smentiti"].append(here)
        elif cycle == "non si sa" and seen == "verde":
            kinds["ora sempreverdi"].append(here)
    print(f"alberi dedotti dal gioco: {len(world.trees)}")
    for (cycle, seen), count in sorted(counts.items()):
        print(f"  {cycle}, nell'infrarosso {seen}: {count}")
    known = np.array([(tree["lat"] * NORTH, tree["lon"] * EAST) for tree in world.trees] + [(one["lat"] * NORTH, one["lon"] * EAST) for one in world.elements if (one.get("tags") or {}).get("natural") == "tree"])
    # Under a wide crown there is one tree, wherever the database puts its sign.
    under = np.full(len(known), SAME)
    under[: len(world.trees)] = [max(SAME, 0.6 * tree.get("diameter_crown", 5.0)) for tree in world.trees]
    rows = world.lines("natural", "tree_row")
    apart = {"già nel gioco": 0, "di un filare della mappa": 0}
    kinds["nuovi, con una chioma"], kinds["nuovi, da guardare"] = [], []
    for here in world.isolated():
        if (np.hypot(known[:, 0] - here[0] * NORTH, known[:, 1] - here[1] * EAST) < under).any():
            apart["già nel gioco"] += 1
        elif min(distance_to(row, here) for row in rows) < ROW:
            apart["di un filare della mappa"] += 1
        else:
            high = world.heights.around(*here, 2.0)
            crown = high.size and np.nanmedian(high) >= 3.0
            kinds["nuovi, con una chioma" if crown or (world.leaf.around(*here, 1.5) > 1).mean() > 0.5 else "nuovi, da guardare"].append(here)
    print(f"alberi isolati del database: {len(world.isolated())}; {', '.join(f'{what} {count}' for what, count in apart.items())}")
    print(f"  nuovi: {len(kinds['nuovi, con una chioma'])} con qualcosa di alto o di verde sopra il punto, {len(kinds['nuovi, da guardare'])} da guardare prima di crederci")
    return kinds


def banks(world: Map, target: pathlib.Path) -> None:
    """The edge of the water as the laser saw it against the map, and how high the quays are."""
    cells = world.banks.cells
    low = np.nan_to_num(cells, nan=99.0) < WATER
    labels, count = ndi.label(low)
    sizes = ndi.sum(low, labels, range(1, count + 1))
    seen = np.isin(labels, 1 + np.flatnonzero(np.array(sizes) > 4000))
    drawn = Image.new("L", (world.banks.columns, world.banks.rows))
    for line in world.lines("natural", "water"):
        ImageDraw.Draw(drawn).polygon([world.banks.at(*point)[::-1] for point in line], fill=1)
    drawn = np.asarray(drawn) > 0
    edge = drawn & ~ndi.binary_erosion(drawn) & ~np.isnan(cells)
    apart = ndi.distance_transform_edt(~(seen & ~ndi.binary_erosion(seen))) * 0.5
    # The pools of the castle are not the canal: their edge has no water near.
    near = apart[edge & (apart < 30)]
    print(f"acqua: {drawn.sum() / 4:,.0f} m2 nella mappa, {seen.sum() / 4:,.0f} dal laser; il bordo della mappa sta a {np.median(near):.1f} m da quello visto (nove volte su dieci entro {np.percentile(near, 90):.1f})")
    away = ndi.distance_transform_edt(~seen) * 0.5
    for start, end in ((0.5, 2), (2, 4), (4, 8), (8, 15), (15, 30)):
        ring = cells[(away > start) & (away <= end) & ~np.isnan(cells)]
        print(f"  fra {start:g} e {end:g} m dall'acqua: quota mediana {np.median(ring):.2f} m, un decimo sotto {np.percentile(ring, 10):.2f}, un decimo sopra {np.percentile(ring, 90):.2f}")
    # Steps of colour a quay shows up in: water, low quay, bank, town.
    steps = [(-9.0, (38, 84, 160)), (WATER, (214, 190, 120)), (0.9, (196, 150, 84)), (1.8, (150, 170, 110)), (2.8, (110, 150, 110)), (3.8, (170, 170, 170)), (5.0, (225, 225, 225))]
    coloured = np.zeros((*cells.shape, 3), dtype=np.uint8)
    for lowest, colour in steps:
        coloured[np.nan_to_num(cells, nan=-99.0) >= lowest] = colour
    under = Grid(world.banks.box, coloured)
    pictures = []
    for name in ("ponte di Tiberio", "porto canale"):
        sheet = Sheet(PLACES[name], photo_of(world, PLACES[name]))
        sheet.lines(world.lines("natural", "water"), "#ff3030")
        pictures.append(sheet.titled(f"{name}: in rosso il bordo dell'acqua di OpenStreetMap"))
        sheet = Sheet(PLACES[name], under)
        sheet.lines(world.lines("natural", "water"), "#ff3030")
        sheet.lines(world.shapes(world.water, "PON_Ponte_viadotto_cavalcavia"), "#ffffff", 3)
        pictures.append(sheet.titled("le quote dal laser, ogni mezzo metro", "blu acqua; ocra banchina bassa (0,35-1,8 m); verde e grigio la città sopra; bianco i ponti del DBTR"))
    together(pictures, target)


def outlines(world: Map, lines: list, moved: tuple[float, float] = (0.0, 0.0)) -> np.ndarray:
    """The outlines filled on half-metre cells over the map, each with its number from 1; `moved` in metres."""
    south, west, north, east = 44.0540, 12.5565, 44.0680, 12.5790
    wide, high = round((east - west) * EAST * 2), round((north - south) * NORTH * 2)
    picture = Image.new("I", (wide, high))
    pen = ImageDraw.Draw(picture)
    for number, line in enumerate(lines, 1):
        if len(line) > 2:
            pen.polygon([(((lon - west) * EAST + moved[0]) * 2, ((north - lat) * NORTH - moved[1]) * 2) for lat, lon in line], fill=number)
    return np.asarray(picture)


def apart_from_cadastre(houses: list[dict]) -> tuple[float, float, float]:
    """How far, east and north, the municipal buildings are from the parcels of the same number, and how many corners then meet."""
    by_number: dict[tuple[str, str], list] = {}
    for house in houses:
        if "NUMERO" in house["campi"]:
            by_number.setdefault((str(house["campi"]["FOGLIO"]).lstrip("0"), str(house["campi"]["NUMERO"])), []).append(house["linee"][0])
    pairs = []
    for path in sorted((ROOT / "data" / "catasto").glob("*.json.gz")):
        for parcel in packed(path)["particelle"]:
            found = re.search(r"_(\d{4})\w*\.(\w+)$", parcel["riferimento"] or parcel["id"])
            corners = np.array([point for ring in parcel["anelli"] for point in ring["punti"]]) * (NORTH, EAST)
            pairs += [(cKDTree(corners), corners, np.array(line[:-1]) * (NORTH, EAST)) for line in (by_number.get((found[1].lstrip("0"), found[2]), []) if found else [])]
    # Nearest corners first within three metres, then closer and closer around what comes out.
    step = np.zeros(2)
    for reach in (3.0, 2.0, 1.2, 0.8, 0.5, 0.5):
        steps = []
        for tree, corners, points in pairs:
            away, nearest = tree.query(points + step)
            steps.append((corners[nearest] - points)[away < reach])
        step = np.median(np.concatenate(steps), axis=0)
    away = np.concatenate([tree.query(points + step)[0] for tree, _, points in pairs])
    return float(step[1]), float(step[0]), float((away < 0.5).mean())


def municipality(world: Map, target: pathlib.Path) -> None:
    """The open data of the Municipality against the map, the database of the Region and the cadastre."""
    folder = ROOT / "data" / "comune"
    data = packed(folder / "edifici.json.gz")
    houses = data["oggetti"]
    east, north, met = apart_from_cadastre(houses)
    print(f"edifici del Comune: {len(houses)}, {sum('NUMERO' in one['campi'] for one in houses)} col mappale; per stare sul catasto vanno spostati di {east:+.2f} m a est e {north:+.2f} a nord; poi il {met:.0%} degli spigoli cade entro mezzo metro")
    moved = (data["da_spostare_m"]["est"], data["da_spostare_m"]["nord"])
    lines = [max(one["linee"], key=len) for one in houses]
    town = outlines(world, lines, moved)
    old, region = outlines(world, world.lines("building")), outlines(world, world.shapes(world.new, "EDI_Edificio"))
    for name, other in (("la mappa", old), ("il DBTR", region)):
        both, either = ((town > 0) & (other > 0)).sum() / 4, ((town > 0) | (other > 0)).sum() / 4
        print(f"  con {name}: in comune {both:,.0f} m2 su {either:,.0f} ({both / either:.0%})")
    whole = np.bincount(town.ravel(), minlength=len(lines) + 1) / 4
    known = np.bincount(town[(old > 0) | (region > 0)], minlength=len(lines) + 1) / 4
    alone = [number for number in range(1, len(lines) + 1) if whole[number] >= 30 and known[number] < 0.1 * whole[number]]
    walls = []
    for number in alone:
        line = np.array(lines[number - 1]) * (NORTH, EAST)
        around = float(np.hypot(*np.diff(line, axis=0).T).sum())
        # Long and thin: a wall drawn with its thickness, towers included.
        if around > 60 and whole[number] / (around / 2) < 4.0:
            walls.append((number, around / 2, whole[number] / (around / 2)))
    print(f"  solo il Comune: {len(alone)} da 30 m2 in su; {len(walls)} sono muri lunghi e sottili, {sum(one[1] for one in walls):.0f} m in tutto")
    marks = packed(folder / "monumenti.json.gz")["oggetti"]
    print(f"monumenti e chiese: {len(marks)}, {sum(one['campi'].get('STATO_ATT') == 'esistente' for one in marks)} interi, {sum('FONDAZIONE' in one['campi'] for one in marks)} col secolo; parchi, rotonde e percorsi col nome: {len(packed(folder / 'parchi.json.gz')['oggetti'])}")
    back = (moved[1] / NORTH, moved[0] / EAST)
    put = [[(lat + back[0], lon + back[1]) for lat, lon in line] for line in lines]
    pictures = []
    for name, box in PLACES.items():
        sheet = Sheet(box, photo_of(world, box))
        sheet.lines(world.lines("building"), "#ff3030")
        sheet.lines(put, "#ffe040", 1)
        sheet.lines([put[number - 1] for number, _, _ in walls], "#40ffff", 3)
        sheet.dots([tuple(one["linee"][0][0]) for one in marks], "#ffffff", 8)
        pictures.append(sheet.titled(f"{name}: in rosso le case della mappa di oggi", "dal Comune, rimessi sul catasto: giallo edifici, azzurro le mura e i muri d'argine; bianco monumenti e chiese"))
    together(pictures, target)


def main() -> None:
    if len(sys.argv) != 2:
        raise SystemExit(__doc__)
    out = pathlib.Path(sys.argv[1])
    out.mkdir(parents=True, exist_ok=True)
    world = Map()
    buildings(world)
    kinds = trees(world)
    pictures = []
    for name, box in PLACES.items():
        sheet = Sheet(box, photo_of(world, box))
        sheet.lines(world.shapes(world.ground, "ACP_Area_di_circolazione_pedonale"), "#40c8ff", 1)
        sheet.lines(world.shapes(world.green, "PSR_Area_verde"), "#40ff60")
        sheet.lines(world.shapes(world.new, "EDI_Edificio"), "#ffe040", 1)
        sheet.lines(world.lines("building"), "#ff3030")
        sheet.lines(world.shapes(world.water, "PON_Ponte_viadotto_cavalcavia"), "#ff60ff", 3)
        sheet.dots(world.isolated(), "#ffffff", 5)
        pictures.append(sheet.titled(f"{name}: in rosso le case della mappa di oggi", "dal DBTR: giallo case, verde aiuole e giardini, azzurro marciapiedi, viola ponti, bianco alberi"))
    together(pictures, out / "fonti-dbtr.jpg")
    pictures = []
    shades = np.array([(26, 26, 30), (70, 100, 60), (110, 160, 80), (170, 220, 110)], dtype=np.uint8)
    leaf = Grid(world.leaf.box, shades[world.leaf.cells])
    for name, box in PLACES.items():
        sheet = Sheet(box, leaf)
        sheet.lines(world.lines("building"), "#606068", 1)
        sheet.dots(kinds["confermati"], "#ffffff", 6)
        sheet.dots(kinds["ora sempreverdi"], "#40c8ff", 6)
        sheet.dots(kinds["smentiti"], "#ff3030", 8)
        sheet.dots(kinds["nuovi, con una chioma"], "#ffd030", 5)
        pictures.append(sheet.titled(f"{name}: foglia viva (più chiaro = più fitta)", "sempreverdi del gioco: bianco confermati, rosso smentiti; azzurro non si sapeva: sono verdi; giallo nuovi dal DBTR"))
    together(pictures, out / "fonti-infrarosso.jpg")
    banks(world, out / "fonti-rive.jpg")
    municipality(world, out / "fonti-comune.jpg")


if __name__ == "__main__":
    main()
