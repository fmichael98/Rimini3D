#!/usr/bin/env python3
"""Scarica dai servizi cartografici della Regione Emilia-Romagna ciò che
OpenStreetMap non dice del centro storico: le quote del terreno e le altezze
vere di ciò che ci sta sopra (edifici, alberi, mura, ponti).

Le fonti sono i modelli altimetrici che la Regione pubblica come servizi
d'immagine: modelli del terreno (DTM, il suolo senza costruzioni) e modelli
delle superfici (DSM, quello che vede un aereo: tetti e chiome). La differenza
fra i due, cella per cella, è l'altezza sul terreno.

Si lancia dal flusso "Dati Regione" di GitHub (o a mano, da un PC collegato:
`python3 scripts/istantanea_regione.py` per le altezze, con `--foto` per la
fotografia dall'alto, con `--terreno` per riscaricare anche il suolo). Servono numpy e Pillow
(`pip install numpy pillow`); il resto è libreria standard.

Solo servizi pubblici, interrogati come li interroga un programma di
cartografia: poche richieste, una alla volta, con il nome del progetto nello
User-Agent. I modelli si compongono, dal più fine e recente al più vecchio, e
ogni cella prende il primo che la copre davvero. "Davvero" va controllato: il
rilievo della costa del 2019, l'unico con i tetti a un metro, si ferma poco
oltre la ferrovia, e dove non è arrivato il servizio risponde con un valore
piatto (più qualche pixel a caso) che non è una quota. Si riconosce così: è lo
stesso numero su gran parte dell'area, e non va d'accordo col terreno del
rilievo regionale. Quale modello ha dato che cosa, con quali diritti
dichiarati, finisce nel rapporto (`data/regione/rapporto.txt`) e dentro i
file. Un dato non credibile (quote fuori scala) non entra nella repo.

Che cosa salva, in `data/regione/`:

* `terreno.json.gz`   quote del suolo sul livello del mare, una ogni 2 m;
* `altezze.json.gz`   altezza sul terreno di ciò che c'è, una ogni metro;
* `edifici.json.gz`   per ogni edificio di OpenStreetMap (dall'istantanea
                      nella repo): quota del suolo e altezze misurate.

L'area è la stessa della richiesta a OpenStreetMap
(`data/osm/centro-storico.overpassql`): una cosa, un posto.
"""

import datetime
import gzip
import io
import json
import math
import pathlib
import re
import sys
import time
import urllib.error
import urllib.parse
import urllib.request
import warnings

ROOT = pathlib.Path(__file__).resolve().parent.parent
AREA = ROOT / "data" / "osm" / "centro-storico.overpassql"
BUILDINGS = ROOT / "data" / "osm" / "centro-storico.osm.json.gz"
OUT = ROOT / "data" / "regione"
REST = "https://servizigis.regione.emilia-romagna.it/arcgis/rest/services"
USER_AGENT = "rimini-game/0.1 (+https://github.com/fmichael98/Rimini3D)"
SOURCE = "Regione Emilia-Romagna, servizi cartografici (geoportale.regione.emilia-romagna.it)"
# The ground: the finest and most recent survey first.
# The Region's own photographs from above, the newest flight over the whole area first.
PHOTOS = ["public/RER2023_24_RGB", "public/RER2025_26_RGB", "public/RER2022_RGB"]
GROUND = ["public/DtmRER2023_24", "public/DtmRER2025_26", "public/DtmRER2022", "public/DTMCosta_Lidar2019", "public/Dtm1x1PST", "public/Dtm5x5"]
# What stands on the ground, each with the ground of its own survey if there
# is one (the same flight: the difference is clean); otherwise the composed one.
SURFACE = [("public/DSMCosta_Lidar2019", "public/DTMCosta_Lidar2019"), ("public/DsmAgea2008", None)]
# Metres added around the area: the ground must not end where the houses do.
MARGIN = 200.0
# Side of a cell asked to the services, and of a cell of the saved ground, in metres.
CELL, GROUND_CELL = 1.0, 2.0
# Rimini is flat and by the sea: anything outside this is not a height of its ground.
GROUND_RANGE = (-10.0, 60.0)
# Nothing in town is taller than this above the ground (the skyscraper is 100 m).
TALLEST = 130.0
# A model that adds less than this share of the area is not worth a seam.
LEAST_SHARE = 0.005
# Two surveys rarely agree on where zero is: a surface model whose low points
# stand further than this from the ground it is compared with is another thing.
LARGEST_SHIFT = 60.0
# How far around the place the map gives it a survey is looked for, in cells.
REACH = 24
# The farthest a survey is slid to sit on the map, in metres: beyond, it is something else that is wrong.
FARTHEST_SLIDE = 10.0
# The widest picture asked in one request, in cells.
WIDEST = 2000
# A value that fills more than this share of a model is not a height: it is "nothing here".
FLAT_SHARE = 0.08
# Two surveys of the same ground agree within this, in metres.
SAME_GROUND = 1.0
# A cell of a patchy survey is believed if this share of the cells around it (within SUPPORT metres) can be.
SUPPORT, SUPPORTED = 12, 0.7

Box = tuple[float, float, float, float]
report: list[str] = []


def say(line: str = "") -> None:
    print(line, flush=True)
    report.append(line)


# Seconds between one request and the next. The services close the door on who takes too much: every
# time it happened some seventy megabytes had gone through, in a little over two minutes. So a snapshot
# asks for as little as it can (pictures compressed, the terrain only when it is asked again) and does
# not linger.
PAUSE = 0.7
# Set when the services stop answering: nothing more is asked, and nothing of this run is kept.
GONE: list[str] = []


def fetch(url: str, timeout: int = 150) -> bytes:
    """One polite request; raises on failure. Once the services refuse, no more is asked of them."""
    if GONE:
        raise urllib.error.URLError(f"i servizi non rispondono più ({GONE[0]})")
    time.sleep(PAUSE)
    request = urllib.request.Request(url, headers={"User-Agent": USER_AGENT})
    try:
        with urllib.request.urlopen(request, timeout=timeout) as answer:
            return answer.read()
    except urllib.error.HTTPError as error:
        if error.code in (403, 429, 503):
            GONE.append(f"HTTP {error.code}")
        raise
    except urllib.error.URLError as error:
        if isinstance(error.reason, ConnectionRefusedError):
            GONE.append("connessione rifiutata")
        raise


def area() -> Box:
    """South, west, north, east of the OpenStreetMap request."""
    found = re.search(r"\[bbox:\s*([0-9.,\s-]+)\]", AREA.read_text(encoding="utf-8"))
    if not found:
        raise SystemExit(f"non trovo l'area in {AREA}")
    south, west, north, east = (float(part) for part in found.group(1).split(","))
    return south, west, north, east


def grown(south: float, west: float, north: float, east: float, metres: float) -> Box:
    lat = metres / 111_320.0
    lon = metres / (111_320.0 * math.cos(math.radians((south + north) / 2)))
    return south - lat, west - lon, north + lat, east + lon


def described(name: str) -> dict | None:
    """What a service says of itself; nothing if it does not answer."""
    try:
        facts = json.loads(fetch(f"{REST}/{name}/ImageServer?f=json", timeout=60))
    except (urllib.error.URLError, TimeoutError, json.JSONDecodeError, ValueError) as error:
        say(f"  {name}: non risponde ({error})")
        return None
    if "error" in facts:
        say(f"  {name}: {facts['error'].get('message', facts['error'])}")
        return None
    say(f"  {name}: celle di {facts.get('pixelSizeX', '?')} x {facts.get('pixelSizeY', '?')}, tipo {facts.get('pixelType', '?')}, capacità {facts.get('capabilities', '?')}")
    return facts


def said(facts: dict) -> dict:
    """What a service says of itself, for the files."""
    return {
        "descrizione": " ".join(str(facts.get("description") or facts.get("serviceDescription") or "").split())[:300],
        "diritti": " ".join(str(facts.get("copyrightText") or "").split())[:300],
        "cella_m": facts.get("pixelSizeX"),
    }


# How far the box a service drew was from the box it was asked, at worst, in metres: for the report.
DRAWN_APART: dict[str, float] = {}
# How many pictures of each service came without their last rows: for the report.
CUT_SHORT: dict[str, int] = {}


def picture(name: str, box: Box, columns: int, rows: int, smooth: bool):
    """The values of a service over a box, on a grid of `columns` x `rows` cells; cells without a value are NaN.

    The services draw square cells *in degrees*, and widen the box they are asked for until it has
    the shape of the picture. At this latitude a degree going east is 0.72 of one going north: a box of
    square cells in metres comes back holding more land than asked, squeezed, and nothing says so
    (the first snapshots were wrong by 28 metres every 100 away from the middle). So the picture is asked
    with square cells in degrees, as fine as ours going north; the service is asked which box it really
    drew; and each of our cells takes the value found at its own place in that box.
    """
    import numpy  # noqa: PLC0415 (only the download needs it)
    from PIL import Image, ImageFile  # noqa: PLC0415

    south, west, north, east = box
    step = (north - south) / rows
    asked_columns = math.ceil((east - west) / step)
    asked_east = west + asked_columns * step
    asked = {
        "bbox": f"{west:.9f},{south:.9f},{asked_east:.9f},{north:.9f}",
        "bboxSR": 4326,
        "imageSR": 4326,
        "size": f"{asked_columns},{rows}",
        "adjustAspectRatio": "false",
        "format": "tiff",
        # Packed without loss: a third of the bytes.
        "compression": "LZ77",
        "pixelType": "F32",
        "noData": -9999,
        # A survey as fine as our cells is taken as it is; a coarser one is smoothed between its points.
        "interpolation": "RSP_BilinearInterpolation" if smooth else "RSP_NearestNeighbor",
    }
    address = f"{REST}/{name}/ImageServer/exportImage"
    drawn = (west, south, asked_east, north)
    if name not in DRAWN_APART:
        # Once for each service (every request costs: see PAUSE): which box does it really draw?
        told = json.loads(fetch(f"{address}?{urllib.parse.urlencode({**asked, 'f': 'json'})}", timeout=240))
        extent = told.get("extent") or {}
        try:
            drawn = tuple(float(extent[key]) for key in ("xmin", "ymin", "xmax", "ymax"))
        except (KeyError, TypeError, ValueError) as error:
            raise ValueError(f"il servizio non dice che riquadro ha disegnato: {json.dumps(told)[:200]}") from error
        reference = extent.get("spatialReference") or {}
        if 4326 not in (reference.get("wkid"), reference.get("latestWkid")) or not (drawn[2] > drawn[0] and drawn[3] > drawn[1]):
            raise ValueError(f"riquadro disegnato in un altro sistema di coordinate: {json.dumps(extent)[:200]}")
    raw = fetch(f"{address}?{urllib.parse.urlencode({**asked, 'f': 'image'})}", timeout=240)
    if raw[:4] not in (b"II*\x00", b"MM\x00*"):
        raise ValueError(f"la risposta non è un'immagine TIFF: {raw[:120]!r}")
    opened = Image.open(io.BytesIO(raw))
    wide, high = opened.size
    if opened.mode != "F" or (wide, high) != (asked_columns, rows):
        raise ValueError(f"immagine inattesa: tipo {opened.mode}, {wide} x {high}")
    try:
        values = numpy.array(opened, dtype=numpy.float32)
    except OSError as error:
        if "truncated" not in str(error):
            raise
        # Some services send certain pictures without their very end: what is there is good, the last
        # rows are not, and are left without a value (another model will give it).
        ImageFile.LOAD_TRUNCATED_IMAGES = True
        try:
            values = numpy.array(Image.open(io.BytesIO(raw)), dtype=numpy.float32)
        finally:
            ImageFile.LOAD_TRUNCATED_IMAGES = False
        # What did not arrive is at the end, and reads as rows of plain zeros: those, and two more for safety.
        missing = 0
        while missing < high and not values[high - 1 - missing].any():
            missing += 1
        values[max(0, high - missing - 2) :, :] = numpy.nan
        CUT_SHORT[name] = CUT_SHORT.get(name, 0) + 1
    values[~numpy.isfinite(values) | (values < -1000.0) | (values > 9000.0)] = numpy.nan
    metres = (111_320.0 * math.cos(math.radians((south + north) / 2)), 111_320.0)
    apart = max(
        abs(drawn[0] - west) * metres[0],
        abs(drawn[2] - asked_east) * metres[0],
        abs(drawn[1] - south) * metres[1],
        abs(drawn[3] - north) * metres[1],
    )
    if name not in DRAWN_APART and apart >= 0.5:
        # A service that draws another box than the one asked cannot be trusted for the pieces not checked.
        raise ValueError(f"il servizio disegna un riquadro diverso da quello chiesto (fino a {apart:.0f} m)")
    DRAWN_APART.setdefault(name, apart)
    # Each of our cells, by its centre, in the picture as it was really drawn.
    lons = west + (numpy.arange(columns) + 0.5) * (east - west) / columns
    lats = north - (numpy.arange(rows) + 0.5) * step
    across = numpy.floor((lons - drawn[0]) / (drawn[2] - drawn[0]) * wide).astype(numpy.int64)
    down = numpy.floor((drawn[3] - lats) / (drawn[3] - drawn[1]) * high).astype(numpy.int64)
    taken = values[numpy.clip(down, 0, high - 1)[:, None], numpy.clip(across, 0, wide - 1)[None, :]]
    taken[(down < 0) | (down >= high), :] = numpy.nan
    taken[:, (across < 0) | (across >= wide)] = numpy.nan
    return taken


def inside_rings(rings: list[list[tuple[float, float]]], box: Box, columns: int, rows: int, into) -> None:
    """Marks in `into` the cells whose centre is inside the rings (lon, lat), by the even-odd rule."""
    import numpy  # noqa: PLC0415

    south, west, north, east = box
    lon_step, lat_step = (east - west) / columns, (north - south) / rows
    lons = [lon for ring in rings for lon, _ in ring]
    lats = [lat for ring in rings for _, lat in ring]
    left, right = max(0, int((min(lons) - west) / lon_step)), min(columns, int((max(lons) - west) / lon_step) + 1)
    top, bottom = max(0, int((north - max(lats)) / lat_step)), min(rows, int((north - min(lats)) / lat_step) + 1)
    if right <= left or bottom <= top:
        return
    grid_x, grid_y = numpy.meshgrid(west + (numpy.arange(left, right) + 0.5) * lon_step, north - (numpy.arange(top, bottom) + 0.5) * lat_step)
    inside = numpy.zeros(grid_x.shape, dtype=bool)
    for ring in rings:
        for (x1, y1), (x2, y2) in zip(ring, ring[1:] + ring[:1]):
            if y1 != y2:
                inside ^= ((y1 > grid_y) != (y2 > grid_y)) & (grid_x < (x2 - x1) * (grid_y - y1) / (y2 - y1) + x1)
    into[top:bottom, left:right] |= inside


def covered(name: str, box: Box, columns: int, rows: int):
    """Where a service really has a survey: the cells inside the footprints of its pictures.

    Outside them the service answers zero, which is not a height. Nothing if
    the service does not tell its footprints.
    """
    import numpy  # noqa: PLC0415

    south, west, north, east = box
    query = urllib.parse.urlencode(
        {
            # 1 = the surveyed pictures; the service also keeps coarse overviews of everything, which are not surveys.
            "where": "Category = 1",
            "geometry": f"{west},{south},{east},{north}",
            "geometryType": "esriGeometryEnvelope",
            "inSR": 4326,
            "spatialRel": "esriSpatialRelIntersects",
            "returnGeometry": "true",
            "outSR": 4326,
            "outFields": "OBJECTID,Name",
            "f": "json",
        }
    )
    try:
        answer = json.loads(fetch(f"{REST}/{name}/ImageServer/query?{query}", timeout=90))
    except (urllib.error.URLError, TimeoutError, json.JSONDecodeError, ValueError) as error:
        say(f"    impronte non lette ({error})")
        return None
    if "features" not in answer:
        say(f"    impronte non date: {json.dumps(answer)[:200]}")
        return None
    mask = numpy.zeros((rows, columns), dtype=bool)
    for feature in answer["features"]:
        rings = [[(float(point[0]), float(point[1])) for point in ring] for ring in (feature.get("geometry") or {}).get("rings", [])]
        if rings:
            inside_rings(rings, box, columns, rows, mask)
    names = ", ".join(str((feature.get("attributes") or {}).get("Name", "?")) for feature in answer["features"][:6])
    say(f"    impronte: {len(answer['features'])} rilievi sull'area ({names}{'…' if len(answer['features']) > 6 else ''}), coprono il {mask.mean():.1%}")
    return mask


def share_around(good, reach: int):
    """For each cell, the share of good cells in the square of `reach` cells around it."""
    import numpy  # noqa: PLC0415

    padded = numpy.pad(good.astype(numpy.float64), reach, mode="edge")
    sums = numpy.pad(padded.cumsum(axis=0).cumsum(axis=1), ((1, 0), (1, 0)))
    side = 2 * reach + 1
    rows, columns = good.shape
    total = sums[side : side + rows, side : side + columns] - sums[:rows, side : side + columns] - sums[side : side + rows, :columns] + sums[:rows, :columns]
    return total / (side * side)


def believed(values, reference=None):
    """Where a model can be believed: not the flat value of "nothing here", not the stray pixels
    around it, and (given a ground to compare with) where it agrees with that ground."""
    import numpy  # noqa: PLC0415

    good = ~numpy.isnan(values)
    if good.any():
        # The same number, to the half centimetre, over a large share of the area.
        steps = numpy.round(values[good] * 200.0).astype(numpy.int64)
        counts = numpy.bincount(steps - steps.min())
        if counts.max() > FLAT_SHARE * values.size:
            flat = (counts.argmax() + steps.min()) / 200.0
            say(f"    il {counts.max() / values.size:.1%} dell'area vale {flat:.3f}: è il vuoto del rilievo, non una quota")
            good &= numpy.abs(numpy.nan_to_num(values, nan=flat) - flat) > 0.0075
    if reference is not None:
        with warnings.catch_warnings():
            warnings.simplefilter("ignore")
            good &= numpy.abs(values - reference) < SAME_GROUND
    return good & (share_around(good, round(SUPPORT / CELL)) > SUPPORTED)


def model(name: str, facts: dict, box: Box, columns: int, rows: int, good_range: tuple[float, float]):
    """A whole model over the area: NaN where it has no survey or no credible value."""
    import numpy  # noqa: PLC0415

    south, west, north, east = box
    smooth = float(facts.get("pixelSizeX") or 1.0) > 1.5 * CELL
    whole = numpy.full((rows, columns), numpy.nan, dtype=numpy.float32)
    # In pieces no wider than the services like.
    for top in range(0, rows, WIDEST):
        for left in range(0, columns, WIDEST):
            high, wide = min(WIDEST, rows - top), min(WIDEST, columns - left)
            piece = (
                north - (north - south) * (top + high) / rows,
                west + (east - west) * left / columns,
                north - (north - south) * top / rows,
                west + (east - west) * (left + wide) / columns,
            )
            whole[top : top + high, left : left + wide] = picture(name, piece, wide, high, smooth)
    if CUT_SHORT.get(name):
        say(f"    {CUT_SHORT[name]} riquadri sono arrivati senza le ultime righe: quelle celle restano senza valore")
    say("    riquadro disegnato dal servizio: quello chiesto (controllato sul primo pezzo)")
    whole[(whole < good_range[0]) | (whole > good_range[1])] = numpy.nan
    surveyed = covered(name, box, columns, rows)
    if surveyed is not None:
        whole[~surveyed] = numpy.nan
    # The footprints say where a survey was flown, not where it left holes.
    whole[~believed(whole)] = numpy.nan
    return whole


def composed(names: list[str], box: Box, columns: int, rows: int, good_range: tuple[float, float]):
    """One model out of many: each cell from the first of the list that covers it.

    Returns the values, what the models used say of themselves, and each model
    alone (to pair it with the surface of its own survey).
    """
    import numpy  # noqa: PLC0415

    whole = numpy.full((rows, columns), numpy.nan, dtype=numpy.float32)
    used, alone = [], {}
    for name in names:
        if not numpy.isnan(whole).any():
            break
        facts = described(name)
        if facts is None:
            continue
        try:
            values = model(name, facts, box, columns, rows, good_range)
        except (urllib.error.URLError, TimeoutError, ValueError, OSError) as error:
            say(f"    non scaricato: {error}")
            continue
        new = numpy.isnan(whole) & ~numpy.isnan(values)
        if new.mean() < LEAST_SHARE:
            say(f"    non serve: copre il {(~numpy.isnan(values)).mean():.1%} dell'area, niente di nuovo")
            continue
        alone[name] = values
        whole[new] = values[new]
        used.append({"servizio": f"{REST}/{name}/ImageServer", "nome": name, "parte": round(float(new.mean()), 4), **said(facts)})
        say(f"    preso per il {new.mean():.1%} dell'area: da {numpy.nanmin(values[new]):.2f} a {numpy.nanmax(values[new]):.2f} m, media {numpy.nanmean(values[new]):.2f} m")
    return whole, used, alone


def photograph(box: Box, columns: int, rows: int) -> bool:
    """Saves the Region's own photograph from above over the area: what colour the roofs really are.

    Only flights the Region owns and publishes as open data (the same of the terrain model); the
    pictures other bodies gave it under their own terms (AGEA, CGR) are not taken. What the service
    says of itself goes with the picture, in `ortofoto.json`.
    """
    import numpy  # noqa: PLC0415
    from PIL import Image  # noqa: PLC0415

    south, west, north, east = box
    for name in PHOTOS:
        facts = described(name)
        if facts is None:
            continue
        rights = " ".join(str(facts.get("copyrightText") or "").split())
        if any(word in rights.lower() for word in ("ristrett", "riservat", "non commerc", "vietat")):
            say(f"    non presa: il servizio dichiara diritti che non sono dati aperti ({rights[:160]})")
            continue
        whole = numpy.zeros((rows, columns, 3), dtype=numpy.uint8)
        # As few pictures as the service allows (it says how large they may be): one, if it fits.
        degrees_wide = (east - west) / ((north - south) / rows)
        allowed = min(int(facts.get("maxImageWidth") or 0), int(facts.get("maxImageHeight") or 0), 4000)
        widest = columns if allowed >= math.ceil(degrees_wide) and allowed >= rows else WIDEST
        try:
            for top in range(0, rows, max(widest, rows) if widest == columns else WIDEST):
                for left in range(0, columns, widest):
                    high = rows - top if widest == columns else min(WIDEST, rows - top)
                    wide = min(widest, columns - left)
                    piece_north = north - (north - south) * top / rows
                    piece_south = north - (north - south) * (top + high) / rows
                    piece_west = west + (east - west) * left / columns
                    piece_east = west + (east - west) * (left + wide) / columns
                    # Square cells in degrees, as for the heights: see `picture`.
                    step = (piece_north - piece_south) / high
                    asked_columns = math.ceil((piece_east - piece_west) / step)
                    asked = {
                        "bbox": f"{piece_west:.9f},{piece_south:.9f},{piece_west + asked_columns * step:.9f},{piece_north:.9f}",
                        "bboxSR": 4326,
                        "imageSR": 4326,
                        "size": f"{asked_columns},{high}",
                        "adjustAspectRatio": "false",
                        "format": "jpg",
                        "compressionQuality": 92,
                        "interpolation": "RSP_BilinearInterpolation",
                    }
                    address = f"{REST}/{name}/ImageServer/exportImage"
                    asked_box = (piece_west, piece_south, piece_west + asked_columns * step, piece_north)
                    drawn = asked_box
                    if (top, left) == (0, 0):
                        # Once: the box really drawn must be the one asked (see `picture`).
                        told = json.loads(fetch(f"{address}?{urllib.parse.urlencode({**asked, 'f': 'json'})}", timeout=240))
                        extent = told.get("extent") or {}
                        drawn = tuple(float(extent[key]) for key in ("xmin", "ymin", "xmax", "ymax"))
                        reference = extent.get("spatialReference") or {}
                        if 4326 not in (reference.get("wkid"), reference.get("latestWkid")) or max(abs(a - b) for a, b in zip(drawn, asked_box)) > 5e-6:
                            raise ValueError(f"il servizio disegna un riquadro diverso da quello chiesto: {json.dumps(extent)[:200]}")
                    raw = fetch(f"{address}?{urllib.parse.urlencode({**asked, 'f': 'image'})}", timeout=240)
                    opened = Image.open(io.BytesIO(raw)).convert("RGB")
                    colours = numpy.array(opened, dtype=numpy.uint8)
                    drawn_high, drawn_wide = colours.shape[:2]
                    lons = piece_west + (numpy.arange(wide) + 0.5) * (piece_east - piece_west) / wide
                    lats = piece_north - (numpy.arange(high) + 0.5) * step
                    across = numpy.clip(numpy.floor((lons - drawn[0]) / (drawn[2] - drawn[0]) * drawn_wide).astype(numpy.int64), 0, drawn_wide - 1)
                    down = numpy.clip(numpy.floor((drawn[3] - lats) / (drawn[3] - drawn[1]) * drawn_high).astype(numpy.int64), 0, drawn_high - 1)
                    whole[top : top + high, left : left + wide] = colours[down[:, None], across[None, :]]
        except (urllib.error.URLError, TimeoutError, ValueError, OSError, KeyError, TypeError) as error:
            say(f"    non scaricata: {error}")
            continue
        brightness = whole.astype(numpy.float32).mean(axis=2)
        blank = float(((brightness < 4) | (brightness > 251)).mean())
        if blank > 0.25:
            say(f"    non serve: il {blank:.0%} dell'area è vuoto (bianco o nero)")
            continue
        target = OUT / "ortofoto.jpg"
        Image.fromarray(whole, mode="RGB").save(target, format="JPEG", quality=88, subsampling=0)
        (OUT / "ortofoto.json").write_text(
            json.dumps(
                {
                    "fonte": SOURCE,
                    "prodotto": "ortofoto a colori: la città vista dall'alto",
                    "servizio": f"{REST}/{name}/ImageServer",
                    "nome": name,
                    **said(facts),
                    "licenza": "dati aperti della Regione Emilia-Romagna: citare la fonte (CC BY 4.0, come dichiarato per i voli della Regione)",
                    "scaricato": datetime.datetime.now(datetime.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
                    # First pixel: north-west corner; rows go south, columns go east.
                    "ovest": west,
                    "nord": north,
                    "est": east,
                    "sud": south,
                    "colonne": columns,
                    "righe": rows,
                    "passo_m": CELL,
                },
                ensure_ascii=False,
                indent=1,
            )
            + "\n",
            encoding="utf-8",
        )
        red, green, blue = (float(value) for value in whole.reshape(-1, 3).mean(axis=0))
        say(f"    presa: {columns} x {rows} punti di {CELL:g} m, colore medio ({red:.0f}, {green:.0f}, {blue:.0f}), {blank:.1%} vuoto; diritti dichiarati: {rights[:160] or 'nessuno scritto nel servizio'}")
        say(f"  salvato {target.relative_to(ROOT)} ({target.stat().st_size} byte)")
        return True
    say("  nessuna fotografia dall'alto presa: i colori dei tetti restano stimati")
    return False


def runs(values) -> list[int]:
    """A grid of small numbers as stretches: value, how many times, value, how many times… row after row."""
    import numpy  # noqa: PLC0415

    flat = values.ravel()
    starts = numpy.concatenate(([0], numpy.flatnonzero(flat[1:] != flat[:-1]) + 1))
    lengths = numpy.diff(numpy.concatenate((starts, [flat.size])))
    return [int(number) for pair in zip(flat[starts].tolist(), lengths.tolist()) for number in pair]


def header(what: str, models: list[dict]) -> dict:
    return {
        "fonte": SOURCE,
        "prodotto": what,
        # The models composed, finest first: `parte` is the share of the area each one gave.
        "modelli": models,
        "licenza": "dati aperti della Regione Emilia-Romagna: citare la fonte (CC BY 4.0 dove non è detto altrimenti)",
        "scaricato": datetime.datetime.now(datetime.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
    }


def save(name: str, content: dict) -> None:
    target = OUT / name
    with gzip.GzipFile(target, "wb", mtime=0) as packed:
        packed.write(json.dumps(content, separators=(",", ":"), ensure_ascii=False).encode())
    say(f"  salvato {target.relative_to(ROOT)} ({target.stat().st_size} byte)")


def whole_numbers(values, scale: float) -> list:
    """Numbers as integers of a smaller unit; `None` where there is no value."""
    import numpy  # noqa: PLC0415

    scaled = numpy.round(values * scale)
    return [None if math.isnan(value) else int(value) for value in scaled.ravel().tolist()]


def outlines() -> dict[str, list[list[tuple[float, float]]]]:
    """The buildings of the OpenStreetMap snapshot: for each, its rings as (lon, lat), courtyards included."""
    with gzip.open(BUILDINGS, "rt", encoding="utf-8") as packed:
        elements = json.load(packed)["elements"]
    found: dict[str, list[list[tuple[float, float]]]] = {}
    for element in elements:
        tags = element.get("tags", {})
        if tags.get("building", "no") == "no":
            continue
        rings = []
        if element["type"] == "way" and len(element.get("geometry", [])) >= 4:
            rings.append([(point["lon"], point["lat"]) for point in element["geometry"]])
        elif element["type"] == "relation":
            for member in element.get("members", []):
                # Inner rings too: by the even-odd rule a courtyard is not building.
                if member.get("role") in ("outer", "inner") and len(member.get("geometry") or []) >= 4:
                    rings.append([(point["lon"], point["lat"]) for point in member["geometry"]])
        if rings:
            found[f"{element['type']}/{element['id']}"] = rings
    return found


def measured(box: Box, ground, above, origin) -> dict:
    """For each building, the ground under it and how high what stands on it is."""
    import numpy  # noqa: PLC0415

    rows, columns = ground.shape
    buildings = {}
    for name, rings in outlines().items():
        inside = numpy.zeros((rows, columns), dtype=bool)
        inside_rings(rings, box, columns, rows, inside)
        cells = int(inside.sum())
        if cells < 6:
            continue
        soil, heights = ground[inside], above[inside]
        known = ~numpy.isnan(heights)
        if known.sum() < max(6, cells * 0.6) or numpy.isnan(soil).all():
            continue
        low, lower, middle, upper, high, top_most = (round(float(value), 1) for value in numpy.percentile(heights[known], [10, 30, 50, 70, 90, 97]))
        buildings[name] = {
            "suolo": round(float(numpy.nanmedian(soil)), 2),
            "celle": cells,
            # Which of the surface models measured it (its place in `modelli`).
            "modello": int(numpy.bincount(origin[inside][known].astype(numpy.int64)).argmax()),
            # Heights above the ground: the share of the footprint lower than each.
            "p10": low,
            "p30": lower,
            "p50": middle,
            "p70": upper,
            "p90": high,
            "p97": top_most,
        }
    return buildings


def outlined(box: Box, columns: int, rows: int):
    """The cells inside the buildings of OpenStreetMap."""
    import numpy  # noqa: PLC0415

    inside = numpy.zeros((rows, columns), dtype=bool)
    for rings in outlines().values():
        inside_rings(rings, box, columns, rows, inside)
    return inside


def put_in_place(name: str, heights, buildings):
    """Slides a surface model to where the drawing of OpenStreetMap is, if it sits a few metres off.

    The mean height inside the outlines of the buildings is highest when a survey sits where the map
    says. An old model made from photographs can be some metres off; the laser ones are not. What is
    found goes in the report. Returns the heights, in place, and the slide applied (metres east, north).
    """
    import numpy  # noqa: PLC0415

    rows, columns = heights.shape
    known = ~numpy.isnan(heights)
    mine = buildings & known
    if mine.sum() < 2000:
        return heights, (0.0, 0.0)
    shape = (rows + 2 * REACH, columns + 2 * REACH)
    spectrum = numpy.fft.rfft2(numpy.clip(numpy.nan_to_num(heights, nan=0.0), 0.0, 12.0), s=shape)
    # scores[down, across]: the mean height found inside the outlines when looking that many cells south and east of them.
    scores = numpy.fft.irfft2(spectrum * numpy.conj(numpy.fft.rfft2(mine.astype(numpy.float32), s=shape)), s=shape) / mine.sum()
    window = numpy.array([[scores[down % shape[0], across % shape[1]] for across in range(-REACH, REACH + 1)] for down in range(-REACH, REACH + 1)])
    down, across = (int(value) - REACH for value in numpy.unravel_index(window.argmax(), window.shape))
    here, best = float(window[REACH, REACH]), float(window.max())
    far = float(window[[0, 0, -1, -1], [0, -1, 0, -1]].mean())
    off = (across * CELL, -down * CELL)
    line = f"    contro i contorni di OpenStreetMap: dentro gli edifici l'altezza media è {here:.1f} m (a {REACH * CELL:g} m di distanza {far:.1f} m)"
    if (down, across) == (0, 0):
        say(line + ": il rilievo è al suo posto")
        return heights, (0.0, 0.0)
    if max(abs(down), abs(across)) * CELL > FARTHEST_SLIDE or best < here + 0.1:
        say(line + f"; il massimo, {best:.1f} m, sarebbe a {off[0]:+.0f} m est e {off[1]:+.0f} m nord: lasciato dov'è")
        return heights, (0.0, 0.0)
    # What the survey shows `across` cells east and `down` cells south of a place belongs to that place.
    moved = numpy.full_like(heights, numpy.nan)
    target_rows = slice(max(0, -down), rows - max(0, down))
    target_columns = slice(max(0, -across), columns - max(0, across))
    source_rows = slice(max(0, down), rows - max(0, -down))
    source_columns = slice(max(0, across), columns - max(0, -across))
    moved[target_rows, target_columns] = heights[source_rows, source_columns]
    say(line + f"; stava {off[0]:+.0f} m a est e {off[1]:+.0f} m a nord del disegno: rimesso al suo posto (dentro gli edifici ora {best:.1f} m)")
    return moved, (-off[0], -off[1])


def surfaces(box: Box, columns: int, rows: int, ground, ground_alone: dict):
    """The height above the ground, composed from the surface models; and which model gave each cell."""
    import numpy  # noqa: PLC0415

    above = numpy.full((rows, columns), numpy.nan, dtype=numpy.float32)
    origin = numpy.full((rows, columns), -1, dtype=numpy.int8)
    used = []
    buildings = outlined(box, columns, rows)
    for name, own_ground in SURFACE:
        if not numpy.isnan(above).any():
            break
        facts = described(name)
        if facts is None:
            continue
        try:
            surface = model(name, facts, box, columns, rows, (GROUND_RANGE[0], GROUND_RANGE[1] + TALLEST + LARGEST_SHIFT))
            under = None
            if own_ground:
                # The ground of the same flight, kept only where it is a survey: where it agrees with the composed ground.
                under = ground_alone.get(own_ground)
                if under is None:
                    own_facts = described(own_ground)
                    under = model(own_ground, own_facts, box, columns, rows, GROUND_RANGE) if own_facts else None
                if under is not None:
                    under = numpy.where(believed(under, ground), under, numpy.nan)
        except (urllib.error.URLError, TimeoutError, ValueError, OSError) as error:
            say(f"    non scaricato: {error}")
            continue
        paired = under is not None
        difference = surface - (under if paired else ground)
        if not numpy.isfinite(difference).any():
            say("    non serve: non si sovrappone al terreno")
            continue
        both = ~numpy.isnan(above) & ~numpy.isnan(difference)
        if both.mean() > 0.02:
            # Where a finer model has already measured the same roofs the two must agree: that says where this one's zero is.
            shift = float(numpy.median(difference[both] - above[both]))
            how = f"confronto con i tetti già misurati, sul {both.mean():.1%} dell'area"
        else:
            # Streets, yards and lawns are a good part of a town: the low end of the differences is the ground itself.
            shift = float(numpy.nanpercentile(difference, 12))
            how = "punti più bassi"
        if abs(shift) > LARGEST_SHIFT:
            say(f"    scartato: sta {shift:.1f} m lontano dal terreno, non è lo stesso riferimento")
            continue
        if paired and abs(shift) <= 0.5:
            shift = 0.0
        else:
            say(f"    riportato sul terreno: spostato di {-shift:.2f} m ({how})")
        difference = numpy.clip(difference - shift, 0.0, TALLEST)
        difference, slid = put_in_place(name, difference, buildings)
        new = numpy.isnan(above) & ~numpy.isnan(difference)
        if new.mean() < LEAST_SHARE:
            say("    non serve: niente di nuovo")
            continue
        origin[new] = len(used)
        above[new] = difference[new]
        used.append(
            {
                "servizio": f"{REST}/{name}/ImageServer",
                "nome": name,
                "parte": round(float(new.mean()), 4),
                "terreno": own_ground if paired else "composto",
                "spostato_m": round(-shift, 2),
                # How far it was slid to sit on the drawing of OpenStreetMap: metres east, metres north.
                "rimesso_a_posto_m": [slid[0], slid[1]],
                **said(facts),
            }
        )
        say(f"    preso per il {new.mean():.1%} dell'area (terreno: {own_ground if paired else 'quello composto'})")
    return above, origin, used


def kept_ground(box: Box, columns: int, rows: int, block: int):
    """The ground already in the repository, on the grid of this run; nothing if it is not there or not this area."""
    import numpy  # noqa: PLC0415

    south, west, north, east = box
    try:
        with gzip.open(OUT / "terreno.json.gz", "rt", encoding="utf-8") as packed:
            saved = json.load(packed)
        coarse_rows, coarse_columns = int(saved["righe"]), int(saved["colonne"])
        same_place = abs(saved["ovest"] - west) < 1e-7 and abs(saved["nord"] - north) < 1e-7
        if not same_place or coarse_rows != rows // block or coarse_columns != columns // block:
            return None
        coarse = numpy.array([numpy.nan if value is None else value / 100.0 for value in saved["quote_cm"]], dtype=numpy.float32)
        coarse = coarse.reshape(coarse_rows, coarse_columns)
    except (OSError, ValueError, KeyError, TypeError):
        return None
    whole = numpy.full((rows, columns), numpy.nan, dtype=numpy.float32)
    whole[: coarse_rows * block, : coarse_columns * block] = numpy.repeat(numpy.repeat(coarse, block, axis=0), block, axis=1)
    models = [{**model, "scaricato": saved.get("scaricato", "?")} for model in saved.get("modelli", [])]
    return whole, models


def save_ground(box: Box, columns: int, rows: int, block: int, coarse, models: list[dict]) -> None:
    south, west, north, east = box
    kept_rows, kept_columns = coarse.shape
    save(
        "terreno.json.gz",
        {
            **header("modello digitale del terreno (quote del suolo sul livello del mare)", models),
            # First value: north-west corner; rows go south, columns go east.
            "ovest": west,
            "nord": north,
            "est": west + (east - west) * kept_columns * block / columns,
            "sud": north - (north - south) * kept_rows * block / rows,
            "colonne": kept_columns,
            "righe": kept_rows,
            "passo_m": GROUND_CELL,
            "quote_cm": whole_numbers(coarse, 100.0),
        },
    )


def main() -> None:
    import numpy  # noqa: PLC0415

    OUT.mkdir(parents=True, exist_ok=True)
    asked = area()
    box = grown(*asked, MARGIN)
    south, west, north, east = box
    height_m = (north - south) * 111_320.0
    width_m = (east - west) * 111_320.0 * math.cos(math.radians((south + north) / 2))
    columns, rows = round(width_m / CELL), round(height_m / CELL)
    say(f"Istantanea dai servizi cartografici della Regione Emilia-Romagna, {datetime.date.today().isoformat()}")
    say(f"area chiesta a OpenStreetMap (sud, ovest, nord, est): {asked}; con {MARGIN:g} m di margine: {columns} x {rows} celle di {CELL:g} m")

    if "--foto" in sys.argv:
        # Only the photograph: a run of its own, so that the heights and the photograph do not
        # have to come through the same door one after the other.
        say("\nfotografia dall'alto (i colori veri dei tetti):")
        taken = photograph(box, columns, rows)
        (OUT / "ortofoto-rapporto.txt").write_text("\n".join(report) + "\n", encoding="utf-8")
        if GONE or not taken:
            sys.exit("la fotografia dall'alto non è arrivata: si riprova più tardi")
        return

    say("\nterreno (il suolo senza costruzioni):")
    block = round(GROUND_CELL / CELL)
    kept = kept_ground(box, columns, rows, block)
    if kept is not None and "--terreno" not in sys.argv:
        # The ground does not change from one month to the next: the one already here is used, and the
        # services are asked only for what stands on it. `--terreno` asks for it again.
        ground, ground_models = kept
        ground_alone: dict = {}
        say(f"  quello già nella repo (scaricato il {ground_models[0].get('scaricato', '?') if ground_models else '?'}); per rifarlo: --terreno")
        surfaces_only = True
    else:
        ground, ground_models, ground_alone = composed(GROUND, box, columns, rows, GROUND_RANGE)
        surfaces_only = False
    empty = float(numpy.isnan(ground).mean())
    if not ground_models or empty > 0.5:
        (OUT / "rapporto.txt").write_text("\n".join(report) + "\n", encoding="utf-8")
        sys.exit("nessun modello del terreno copre l'area: vedi il rapporto qui sopra")
    low, middle, high = numpy.nanpercentile(ground, [2, 50, 98])
    say(f"  terreno composto: {empty:.1%} senza dato; quote dal {low:.2f} (2%) al {high:.2f} m (98%), mediana {middle:.2f} m")
    # The saved ground is coarser: the mean of each block of cells.
    kept_rows, kept_columns = rows // block, columns // block
    blocks = ground[: kept_rows * block, : kept_columns * block].reshape(kept_rows, block, kept_columns, block)
    with warnings.catch_warnings():
        warnings.simplefilter("ignore")  # a block of empty cells stays empty: no need to be told
        coarse = numpy.nanmean(blocks, axis=(1, 3))
    if not surfaces_only:
        save_ground(box, columns, rows, block, coarse, ground_models)

    say("\nsuperfici (tetti, chiome, mura: quello che vede un aereo):")
    above, origin, surface_models = surfaces(box, columns, rows, ground, ground_alone)
    if not surface_models:
        say("  nessun modello delle superfici copre l'area: le altezze degli edifici restano stimate")
    else:
        say(f"  altezza sul terreno: {numpy.isnan(above).mean():.1%} senza dato, mediana {numpy.nanmedian(above):.1f} m, il 10% più alto sopra {numpy.nanpercentile(above, 90):.1f} m, massimo {numpy.nanmax(above):.1f} m")
        what = "altezza sul terreno: modello delle superfici meno modello del terreno"
        save(
            "altezze.json.gz",
            {**header(what, surface_models), "ovest": west, "nord": north, "est": east, "sud": south, "colonne": columns, "righe": rows, "passo_m": CELL, "altezze_dm": whole_numbers(above, 10.0), "modello_a_tratti": runs(origin)},
        )
        buildings = measured(box, ground, above, origin)
        tall = sorted(buildings.items(), key=lambda item: item[1]["p90"], reverse=True)[:5]
        by_model = [sum(1 for facts in buildings.values() if facts["modello"] == index) for index in range(len(surface_models))]
        say(f"  edifici di OpenStreetMap misurati: {len(buildings)} su {len(outlines())} (per modello: {by_model})")
        say(f"  altezza tipica (mediana delle mediane): {numpy.median([facts['p50'] for facts in buildings.values()]):.1f} m; i più alti: " + ", ".join(f"{name} {facts['p90']} m" for name, facts in tall))
        save("edifici.json.gz", {**header(what + ", riassunta per edificio di OpenStreetMap", surface_models), "edifici": buildings})

    (OUT / "rapporto.txt").write_text("\n".join(report) + "\n", encoding="utf-8")
    if GONE:
        sys.exit(f"i servizi della Regione hanno smesso di rispondere a metà ({GONE[0]}): questa istantanea non va tenuta, si riprova più tardi")
    if not surface_models:
        sys.exit("nessun modello delle superfici: questa istantanea non va tenuta")


if __name__ == "__main__":
    main()
