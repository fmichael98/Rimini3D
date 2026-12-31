#!/usr/bin/env python3
"""Porta nelle altezze del gioco il laser nazionale a 1 m del Ministero dell'Ambiente.

Il Piano Straordinario di Telerilevamento Ambientale (PST-A) ha rilevato col laser i fiumi d'Italia e
ciò che hanno attorno; attorno al Marecchia c'è più di mezzo centro di Rimini (voli dal 13 febbraio al
10 giugno 2008, contratto 140). Per ogni metro dà tre quote sul mare: il primo ritorno dell'impulso (ciò
che si incontra per primo: tetti, chiome, gru), l'ultimo (ciò che sta sotto i rami e i fili) e il suolo.

I dati si scaricano solo a mano, con un browser vero, da https://sim.mase.gov.it/pst/ («Cerca prodotti»,
un rettangolo attorno al centro, prodotti LiDAR «DSM First», «DSM Last» e «DTM», griglia 1x1). Questi li
ha scaricati l'autore il 30 dicembre 2026: tavolette D44051255-57 e D44061255-57. Sono 72 MB e nella repo
non entrano. Scompattati i tre zip in una cartella (non importa come divisa):

    git show ef5728a:data/regione/altezze.json.gz > target/altezze-regione.json.gz
    python3 scripts/laser_nazionale.py --tavolette CARTELLA --base target/altezze-regione.json.gz

(`--base`: le altezze della sola Regione, com'erano prima di questo script; senza, quelle nella repo, e il
passo 4 si salta se il laser c'è già, perché sotto le sue celle il modello del 2008 non c'è più.)

Lo script:

1. unisce le tavolette e toglie dal primo e dall'ultimo ritorno il suolo **dello stesso volo**: resta
   l'altezza sul suolo;
2. rimette il rilievo sul disegno della mappa: cerca lo spostamento che fa cadere i muri sui contorni di
   OpenStreetMap (la mappa sta circa un metro più a sud del vero, lo dice anche il database topografico);
3. sceglie il ritorno, cella per cella: sopra un edificio il primo, ma non più alto dell'ultimo che gli
   sta attorno (via i rami, i fili e le gru sopra i tetti, senza perdere l'orlo delle gronde); altrove il
   primo (chiome comprese), via solo ciò che è lungo, sottile e sospeso: bracci di gru e fili;
4. ritara il modello del 2008 a 2 m, che resta dove il laser non c'è. I due sono dello stesso anno e si
   sovrappongono su mezza città: sui tetti il modello sta più in alto di oltre un metro (era stato messo
   a zero solo sul 6% dell'area, verso mare), e di quel tanto si abbassa (`--zero-com-era` lo lascia
   dov'è);
5. lo mette in `data/regione/altezze.json.gz` al posto del modello del 2008 a 2 m, dove c'è; il laser
   della costa del 2019 resta com'è (i due non si toccano), e fuori resta ciò che c'era. Ogni cella dice
   da quale rilievo viene (`modello_a_tratti`), e ogni rilievo ha accanto ente, voli, licenza e data;
6. rifà `data/regione/edifici.json.gz` (le altezze riassunte per edificio) dalle celle nuove, e scrive
   `data/regione/fronde.json.gz`: dove la luce passa fra i rami e dove il suolo è cambiato dal 2008, per
   `scripts/alberi_dal_laser.py`.

Dopo vanno rilanciati `scripts/tetti_dal_laser.py` e `scripts/alberi_dal_laser.py`. ATTENZIONE: un'altra istantanea della Regione
(`scripts/istantanea_regione.py`, flusso «Dati Regione») riscrive le altezze **senza** il laser nazionale.
Dopo, dal ramo, si rimettono le celle dell'ultima versione buona, senza bisogno delle tavolette:

    git show COMMIT_CON_IL_LASER:data/regione/altezze.json.gz > target/altezze-col-laser.json.gz
    python3 scripts/laser_nazionale.py --da target/altezze-col-laser.json.gz

Servono numpy e tifffile. Stessi dati, stesso file: niente date né casualità.
"""

from __future__ import annotations

import gzip
import json
import math
import pathlib
import sys

import istantanea_regione as regione

HEIGHTS = regione.OUT / "altezze.json.gz"
BUILDINGS = regione.OUT / "edifici.json.gz"
GROUND = regione.OUT / "terreno.json.gz"
LEAVES = regione.OUT / "fronde.json.gz"

NAME = "PST-A/LiDAR-1x1/contratto-140"
SURVEY = {
    "servizio": "https://sim.mase.gov.it/pst/",
    "nome": NAME,
    "fonte": "Ministero dell'Ambiente e della Sicurezza Energetica, Geoportale nazionale: Piano Straordinario di Telerilevamento Ambientale (PST-A), LiDAR con risoluzione a terra 1 metro, Regione Emilia-Romagna (DSM First, DSM Last, DTM)",
    "licenza": "CC BY 4.0 (https://creativecommons.org/licenses/by/4.0/)",
    "voli": "2008-02-13/2008-06-10",
    "terreno": "DTM dello stesso volo",
    "descrizione": "primo e ultimo ritorno meno il suolo dello stesso volo; ritagliato, rimesso sul disegno della mappa, senza gru né fili (scripts/laser_nazionale.py)",
    "cella_m": 1.0,
}
# What stands for "nothing measured here" in the files.
EMPTY = -9000.0
# How far around its place the survey is looked for, and by what steps, in metres.
REACH, STEP = 2.0, 0.25
# The two strips, just inside and just outside the walls, whose heights are compared: metres wide.
STRIP = 2.0
# Above a building, the first return is believed up to this much over the last returns around it, in
# metres: a chimney is there for both, a branch or the arm of a crane only for the first.
OVERHEAD = 0.5
# Off the buildings, what hangs this much over the last return, on a strip no wider than two cells and at
# least this long, is a crane or a wire, in metres.
HANGING, LONG = 5.0, 12.0
# The light of the laser goes through leaves and branches and not through tiles: where the last return is
# this much under the first, on something at least this high, there is a crown, in metres.
THROUGH, CROWN = 1.0, 2.0
# The ground has been dug or filled where the two surveys of it are further apart than this, in metres.
MOVED = 0.5


def say(line: str = "") -> None:
    print(line, flush=True)


def tiles(folder: pathlib.Path, product: str):
    """The tiles of a product made one, north side up: the values, and the longitude and latitude of the
    north-west corner with the side of a cell in degrees."""
    import numpy  # noqa: PLC0415
    import tifffile  # noqa: PLC0415

    read = []
    for path in sorted(folder.rglob(f"*_{product}.tiff")):
        with tifffile.TiffFile(path) as file:
            page = file.pages[0]
            side = float(page.tags["ModelPixelScaleTag"].value[0])
            # The point is the middle of the first cell.
            lon, lat = (float(value) for value in page.tags["ModelTiepointTag"].value[3:5])
            read.append((lon - side / 2.0, lat + side / 2.0, side, page.asarray().astype(numpy.float32)))
    if not read:
        sys.exit(f"nessuna tavoletta *_{product}.tiff in {folder}")
    side = read[0][2]
    west, north = min(tile[0] for tile in read), max(tile[1] for tile in read)
    places = [(round((north - lat) / side), round((lon - west) / side), values) for lon, lat, _, values in read]
    rows = max(row + values.shape[0] for row, _, values in places)
    columns = max(column + values.shape[1] for _, column, values in places)
    whole = numpy.full((rows, columns), numpy.nan, dtype=numpy.float32)
    for row, column, values in places:
        whole[row : row + values.shape[0], column : column + values.shape[1]] = numpy.where(values > EMPTY, values, numpy.nan)
    say(f"  {product}: {len(read)} tavolette, {rows} x {columns} celle, {float(numpy.isfinite(whole).mean()):.1%} con un valore")
    return whole, (west, north, side)


class Frame:
    """The grid of the heights of the game: one cell a metre, along meridians and parallels."""

    def __init__(self, saved: dict):
        self.columns, self.rows = int(saved["colonne"]), int(saved["righe"])
        self.box = (float(saved["sud"]), float(saved["ovest"]), float(saved["nord"]), float(saved["est"]))
        south, west, north, east = self.box
        # Metres in a degree, as in the other scripts.
        self.north_m = 110_950.0
        self.east_m = 111_320.0 * math.cos(math.radians((south + north) / 2.0))
        self.saved = saved

    def sampled(self, values, corner, slide: tuple[float, float]):
        """A grid of the survey read at the middle of every cell of ours, as if it had been slid by some
        metres east and north."""
        import numpy  # noqa: PLC0415

        south, west, north, east = self.box
        left, top, side = corner
        lon = west + (numpy.arange(self.columns) + 0.5) * (east - west) / self.columns - slide[0] / self.east_m
        lat = north - (numpy.arange(self.rows) + 0.5) * (north - south) / self.rows - slide[1] / self.north_m
        across, down = numpy.floor((lon - left) / side).astype(numpy.int64), numpy.floor((top - lat) / side).astype(numpy.int64)
        taken = numpy.full((self.rows, self.columns), numpy.nan, dtype=numpy.float32)
        in_rows, in_columns = (down >= 0) & (down < values.shape[0]), (across >= 0) & (across < values.shape[1])
        taken[numpy.ix_(in_rows, in_columns)] = values[numpy.ix_(down[in_rows], across[in_columns])]
        return taken


def spread(mask, steps: int):
    """A mask grown by some cells on its four sides."""
    grown = mask.copy()
    for _ in range(steps):
        wider = grown.copy()
        wider[1:] |= grown[:-1]
        wider[:-1] |= grown[1:]
        wider[:, 1:] |= grown[:, :-1]
        wider[:, :-1] |= grown[:, 1:]
        grown = wider
    return grown


def around(values, pick):
    """The largest (or the smallest) value of the nine cells around each, the empty ones left out."""
    import numpy  # noqa: PLC0415

    filler = -numpy.inf if pick is numpy.fmax else numpy.inf
    padded = numpy.pad(values, 1, constant_values=numpy.nan)
    best = numpy.full(values.shape, filler, dtype=numpy.float32)
    rows, columns = values.shape
    for down in range(3):
        for across in range(3):
            best = pick(best, padded[down : down + rows, across : across + columns])
    return numpy.where(numpy.isfinite(best), best, numpy.nan).astype(numpy.float32)


def in_place(frame: Frame, last, corner, buildings) -> tuple[float, float]:
    """How far, in metres east and north, the survey is to be slid to sit on the map: where the step
    between just inside and just outside the walls is the highest."""
    import numpy  # noqa: PLC0415

    strip = round(STRIP)
    inside, outside = buildings & spread(~buildings, strip), ~buildings & spread(buildings, strip)
    found = []
    steps = round(REACH / STEP)
    for east in range(-steps, steps + 1):
        for north in range(-steps, steps + 1):
            slide = (east * STEP, north * STEP)
            heights = numpy.clip(frame.sampled(last, corner, slide), 0.0, 15.0)
            found.append((float(numpy.nanmean(heights[inside]) - numpy.nanmean(heights[outside])), slide))
    best = max(found)
    here = next(score for score, slide in found if slide == (0.0, 0.0))
    say(f"  gradino medio ai muri della mappa: {here:.2f} m dov'è, {best[0]:.2f} m spostandolo di {best[1][0]:+.2f} m a est e {best[1][1]:+.2f} m a nord: rimesso lì")
    return best[1]


def hanging(first, last):
    """The arms of the cranes and the wires: long, thin, with nothing under them."""
    import numpy  # noqa: PLC0415

    # What a square of three cells does not fit in.
    opened = around(around(first, numpy.fmin), numpy.fmax)
    thin = (first - last > HANGING) & (first - opened > HANGING)
    kept = numpy.zeros(thin.shape, dtype=bool)
    seen = numpy.zeros(thin.shape, dtype=bool)
    rows, columns = thin.shape
    for start in zip(*(places.tolist() for places in numpy.nonzero(thin))):
        if seen[start]:
            continue
        seen[start] = True
        stack, cells = [start], []
        while stack:
            row, column = stack.pop()
            cells.append((row, column))
            for next_row in range(max(0, row - 1), min(rows, row + 2)):
                for next_column in range(max(0, column - 1), min(columns, column + 2)):
                    if thin[next_row, next_column] and not seen[next_row, next_column]:
                        seen[next_row, next_column] = True
                        stack.append((next_row, next_column))
        reach = math.hypot(max(cell[0] for cell in cells) - min(cell[0] for cell in cells), max(cell[1] for cell in cells) - min(cell[1] for cell in cells))
        if reach >= LONG:
            for cell in cells:
                kept[cell] = True
    return kept


def chosen(first, last, lines, buildings):
    """The height of each cell, out of the first and the last return."""
    import numpy  # noqa: PLC0415

    on_roofs = numpy.fmin(first, around(last, numpy.fmax) + OVERHEAD)
    heights = numpy.where(buildings, on_roofs, numpy.where(lines, last, first))
    say(f"  sopra gli edifici, tolto ciò che pende sui tetti da {int((buildings & (first - on_roofs > 1.0)).sum())} celle; altrove, {int((lines & ~buildings).sum())} celle di gru e fili")
    return numpy.clip(heights, 0.0, regione.TALLEST)


def saved_heights(saved: dict):
    """The heights of a file and which survey gave each, as grids."""
    import numpy  # noqa: PLC0415

    shape = (int(saved["righe"]), int(saved["colonne"]))
    heights = numpy.array([numpy.nan if value is None else value / 10.0 for value in saved["altezze_dm"]], dtype=numpy.float32).reshape(shape)
    runs = saved["modello_a_tratti"]
    origin = numpy.repeat(numpy.array(runs[0::2], dtype=numpy.int8), numpy.array(runs[1::2])).reshape(shape)
    return heights, origin


def laid(above, origin, models: list[dict], mine, survey: dict):
    """The national survey put among the others, where it has a value and no laser finer or later has
    one: the heights, which survey gave each cell, and the surveys, finest first."""
    import numpy  # noqa: PLC0415

    # The others, without an older copy of this one.
    old = [index for index, model in enumerate(models) if model.get("nome") == NAME]
    for index in old:
        above = numpy.where(origin == index, numpy.nan, above)
        origin = numpy.where(origin == index, -1, origin)
    lasers = [index for index, model in enumerate(models) if index not in old and float(model.get("cella_m") or 2.0) < 1.5]
    takes = numpy.isfinite(mine) & ~numpy.isin(origin, lasers)
    order = lasers + ["mine"] + [index for index in range(len(models)) if index not in lasers and index not in old]
    placed = numpy.full(origin.shape, -1, dtype=numpy.int8)
    listed = []
    for place, index in enumerate(order):
        cells = takes if index == "mine" else (origin == index) & ~takes
        placed[cells] = place
        listed.append({**(survey if index == "mine" else models[index]), "parte": round(float(cells.mean()), 4)})
    return numpy.where(takes, mine, above).astype(numpy.float32), placed, listed


def taken_from(path: pathlib.Path, shape: tuple[int, int]):
    """The cells of the national survey in an older file of heights, and what the file says of it."""
    import numpy  # noqa: PLC0415

    with gzip.open(path, "rt", encoding="utf-8") as packed:
        saved = json.load(packed)
    heights, whose = saved_heights(saved)
    known = [(index, model) for index, model in enumerate(saved.get("modelli", [])) if model.get("nome") == NAME]
    if not known or heights.shape != shape:
        sys.exit(f"{path}: il laser nazionale non c'è, o la griglia è un'altra")
    index, survey = known[0]
    return numpy.where(whose == index, heights, numpy.nan), survey


def smeared(values):
    """Heights as the coarse model shows them: spread around as a bell two metres wide (`docs/DATI.md`)."""
    import numpy  # noqa: PLC0415

    weights = numpy.exp(-(numpy.arange(-6, 7) ** 2) / 8.0)
    weights /= weights.sum()
    for axis in (0, 1):
        values = numpy.apply_along_axis(numpy.convolve, axis, values, weights, mode="same")
    return values


def coarse_zero(above, origin, models: list[dict], mine, buildings):
    """Brings the coarse models down (or up) to the laser: by how much they differ over the roofs both
    measured, far from every wall. The heights, and the models with what was done to them."""
    import numpy  # noqa: PLC0415

    known = numpy.isfinite(mine)
    seen = smeared(numpy.nan_to_num(mine, nan=0.0))
    whole = smeared(known.astype(numpy.float32)) > 0.98
    roofs = buildings & ~spread(~buildings, 4) & whole
    above, models = above.copy(), [dict(model) for model in models]
    for index, model in enumerate(models):
        both = roofs & (origin == index)
        if float(model.get("cella_m") or 2.0) < 1.5 or model.get("nome") == NAME or both.sum() < 10_000:
            continue
        off = round(float(numpy.median(above[both] - seen[both])), 2)
        cells = origin == index
        above[cells] = numpy.clip(above[cells] - off, 0.0, None)
        model["spostato_m"] = round(float(model.get("spostato_m") or 0.0) - off, 2)
        model["ritarato"] = f"{-off:+.2f} m, sui tetti che ha in comune col laser nazionale ({int(both.sum())} celle a più di 4 m dai muri)"
        say(f"  {model['nome']}: sui tetti in comune ({int(both.sum())} celle) sta {off:+.2f} m sul laser: ritarato")
    return above, models


def ground_of(frame: Frame):
    """The ground of the Region on our grid, for the summary of each building."""
    import numpy  # noqa: PLC0415

    with gzip.open(GROUND, "rt", encoding="utf-8") as packed:
        saved = json.load(packed)
    coarse = numpy.array([numpy.nan if value is None else value / 100.0 for value in saved["quote_cm"]], dtype=numpy.float32).reshape(int(saved["righe"]), int(saved["colonne"]))
    block = round(float(saved["passo_m"]))
    whole = numpy.repeat(numpy.repeat(coarse, block, axis=0), block, axis=1)
    ground = numpy.full((frame.rows, frame.columns), numpy.nan, dtype=numpy.float32)
    rows, columns = min(frame.rows, whole.shape[0]), min(frame.columns, whole.shape[1])
    ground[:rows, :columns] = whole[:rows, :columns]
    return ground


def write(path: pathlib.Path, content: dict) -> None:
    with gzip.GzipFile(path, "wb", mtime=0) as packed:
        packed.write(json.dumps(content, separators=(",", ":"), ensure_ascii=False).encode())
    say(f"  salvato {path.relative_to(regione.ROOT)} ({path.stat().st_size} byte)")


def leaves(first, last, soil, lines, buildings, survey: dict, frame: Frame) -> None:
    """Writes what `scripts/alberi_dal_laser.py` wants to know beside the heights: where the light went
    through (a tree and not a shed), and where the ground of today is not that of 2008 (dug or filled
    since: whatever stood there is gone)."""
    through = (first - last > THROUGH) & (first > CROWN) & ~lines
    moved = abs(soil - ground_of(frame)) > MOVED
    moved = spread(~spread(~moved, 1), 1)
    south, west, north, east = frame.box
    say(f"  celle in cui la luce passa fra le fronde: {int((through & ~buildings).sum())} fuori dagli edifici, {int((through & buildings).sum())} sopra")
    write(
        LEAVES,
        {
            "prodotto": f"dove l'ultimo ritorno del laser sta più di {THROUGH:g} m sotto il primo, su cose alte più di {CROWN:g} m: rami e foglie (e gli orli dei tetti)",
            **{key: survey[key] for key in ("fonte", "licenza", "voli", "scaricato", "nome")},
            **{"ovest": west, "nord": north, "est": east, "sud": south, "colonne": frame.columns, "righe": frame.rows},
            # 0 and 1 in turn, how many cells each, row after row from the north-west corner.
            "attraversate_a_tratti": regione.runs(through.astype("int8")),
            # The same way: where the ground of the Region (2023-24) is more than half a metre from that of 2008.
            "suolo_cambiato_a_tratti": regione.runs(moved.astype("int8")),
        },
    )


def from_tiles(folder: pathlib.Path, frame: Frame, buildings):
    """The heights of the national survey on our grid, from the tiles somebody downloaded."""
    say("Laser nazionale a 1 m (PST-A), tavolette:")
    (first, corner), (last, _), (soil, _) = (tiles(folder, product) for product in ("DSMFirst", "DSMLast", "DTM"))
    first, last = first - soil, last - soil
    slide = in_place(frame, last, corner, buildings)
    first, last = frame.sampled(first, corner, slide), frame.sampled(last, corner, slide)
    survey = {**SURVEY, "rimesso_a_posto_m": list(slide), "spostato_m": 0.0, "scaricato": argument("--scaricato", "2026-12-30")}
    lines = hanging(first, last)
    leaves(first, last, frame.sampled(soil, corner, slide), lines, buildings, survey, frame)
    return chosen(first, last, lines, buildings), survey


def argument(name: str, default: str = "") -> str:
    return sys.argv[sys.argv.index(name) + 1] if name in sys.argv else default


def main() -> None:
    import numpy  # noqa: PLC0415

    folder, older = argument("--tavolette"), argument("--da")
    if not folder and not older:
        sys.exit(__doc__)
    with gzip.open(argument("--base", str(HEIGHTS)), "rt", encoding="utf-8") as packed:
        saved = json.load(packed)
    frame = Frame(saved)
    buildings = regione.outlined(frame.box, frame.columns, frame.rows)
    if older:
        mine, survey = taken_from(pathlib.Path(older), (frame.rows, frame.columns))
    else:
        mine, survey = from_tiles(pathlib.Path(folder), frame, buildings)
    before, origin = saved_heights(saved)
    models = saved["modelli"]
    if "--zero-com-era" not in sys.argv:
        before, models = coarse_zero(before, origin, models, mine, buildings)
    heights, placed, models = laid(before, origin, models, mine, survey)
    for model in models:
        say(f"  {model['nome']}: {model['parte']:.1%} della griglia")
    whose = "; ".join(sorted({model.get("fonte", regione.SOURCE) for model in models}, reverse=True))
    head = {
        **{key: saved[key] for key in ("prodotto", "scaricato")},
        "fonte": whose,
        "modelli": models,
        "licenza": "CC BY 4.0: citare la fonte di ogni rilievo (`modelli`: `fonte` e `licenza` dove non è la Regione Emilia-Romagna)",
    }
    write(HEIGHTS, {**saved, **head, "altezze_dm": regione.whole_numbers(heights, 10.0), "modello_a_tratti": regione.runs(placed)})
    told = regione.measured(frame.box, ground_of(frame), heights, placed)
    say(f"  edifici riassunti: {len(told)} (per rilievo: {[sum(1 for facts in told.values() if facts['modello'] == index) for index in range(len(models))]})")
    write(BUILDINGS, {**head, "prodotto": f"{saved['prodotto']}, riassunta per edificio di OpenStreetMap", "edifici": told})


if __name__ == "__main__":
    main()
