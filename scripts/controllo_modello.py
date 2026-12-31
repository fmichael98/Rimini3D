#!/usr/bin/env python3
"""Confronta il mondo generato col modello delle superfici della Regione Emilia-Romagna e dice quali
edifici sono più sbagliati.

Prima si fa scrivere al gioco com'è visto dall'alto:

    cargo run --release -p rimini-tools -- above --file data/osm/centro-storico.osm.json.gz

(`target/dall-alto/edifici.json`: ogni edificio com'è costruito, corpo per corpo;
`target/dall-alto/modello.json.gz`: quanto è alto il mondo generato sopra ogni metro quadrato). Poi:

    python3 scripts/controllo_modello.py [--dall-alto target/dall-alto] [--uscita CARTELLA] [--altezze FILE]

(`--altezze`: un altro file di altezze al posto di `data/regione/altezze.json.gz`, per confrontare la
città di prima col rilievo di adesso.)

Per ogni edificio, sulle celle lontane dai muri (lì un rilievo vede mezzo tetto e mezza strada),
confronta l'altezza sul suolo del modello del gioco con quella misurata (`data/regione/altezze.json.gz`):
scarto medio (col segno: positivo = il gioco è più alto), scarto medio in valore assoluto, scarto
massimo (il 95° percentile), e quanta parte del tetto sbaglia di più di due metri. Poi cerca gli
edifici della mappa sopra i quali il rilievo non vede niente, e i volumi che il rilievo vede dove la
mappa non ha edifici (non le chiome: quelle si riconoscono dal colore nella fotografia).

Scrive `controllo-modello.json` (per l'app di rilievo: un punteggio per edificio della mappa, `way/…`)
e `controllo-modello.md` (l'elenco dei peggiori, centro per centro). Servono numpy e Pillow.
"""

from __future__ import annotations

import gzip
import json
import math
import pathlib
import sys

import numpy

import tetti_dal_laser as tetti

ROOT = tetti.ROOT
# The centres the work goes by: name, east, north (metres from the origin), radius. The same of
# `fabbisogno.py`.
CENTRES = [
    ("Piazza Cavour", -133.0, -9.0, 170.0),
    ("Arco d'Augusto", 282.0, -433.0, 170.0),
    ("Ponte di Tiberio", -288.0, 286.0, 170.0),
    ("Stazione", 501.0, 348.0, 190.0),
]
REST = "Il resto della città"
# How far from the walls a cell is compared, in metres (fine survey, coarse survey): as the game does
# when it cuts a block into its bodies.
INSET = (1.0, 2.0)
# How wide the coarse survey spreads every height, in metres (and in cells: they are of one metre).
GLASS = 2.0
# Fewer cells than this, and a building is not compared.
FEWEST = 6
# A cell is wrong when the game and the survey differ by more than this, in metres.
WRONG = 2.0
# Under this, in metres, the survey sees nothing standing.
NOTHING = 2.5
# A volume the map does not have: at least this high, in metres, and this large, in m².
VOLUME = (4.0, 40.0)
# How many of the worst are written out for each centre.
LISTED = 25


def model(path: pathlib.Path, survey: tetti.Survey):
    """The game's own heights above its ground, on the cells of the survey; NaN where it has nothing."""
    told = json.load(gzip.open(path))
    columns, rows = told["colonne"], told["righe"]
    top = numpy.array([numpy.nan if value is None else value / 10.0 for value in told["cima_dm"]], dtype=numpy.float32).reshape(rows, columns)
    ground = numpy.array([numpy.nan if value is None else value / 10.0 for value in told["suolo_dm"]], dtype=numpy.float32).reshape(rows, columns)
    above = top - ground
    west, north = tetti.plan(told["nord"], told["ovest"])
    east, south = tetti.plan(told["sud"], told["est"])
    # Each cell of the survey, by its middle, in the grid of the game.
    xs = survey.west + (numpy.arange(survey.columns) + 0.5) * survey.step_x
    ys = survey.north - (numpy.arange(survey.rows) + 0.5) * survey.step_y
    across = numpy.floor((xs - west) / (east - west) * columns).astype(numpy.int64)
    down = numpy.floor((north - ys) / (north - south) * rows).astype(numpy.int64)
    taken = above[numpy.clip(down, 0, rows - 1)[:, None], numpy.clip(across, 0, columns - 1)[None, :]]
    taken[(down < 0) | (down >= rows), :] = numpy.nan
    taken[:, (across < 0) | (across >= columns)] = numpy.nan
    return taken


def through_the_glass(survey: tetti.Survey, game):
    """The game as each survey would have seen it: the coarse one spreads every height around as a bell
    two metres wide (measured on the walls along the streets, `docs/DATI.md`), the fine one does not."""
    known = numpy.nan_to_num(game, nan=0.0)
    weights = numpy.exp(-(numpy.arange(-6, 7) ** 2) / (2.0 * GLASS * GLASS))
    weights /= weights.sum()
    seen = known.copy()
    for axis in (0, 1):
        seen = numpy.apply_along_axis(numpy.convolve, axis, seen, weights, mode="same")
    fine = numpy.zeros(known.shape, dtype=bool)
    for which, cell in enumerate(survey.cells):
        if cell <= tetti.FINE_CELL:
            fine |= survey.model == which
    seen = numpy.where(fine, known, seen).astype(numpy.float32)
    seen[numpy.isnan(game)] = numpy.nan
    return seen


def centre_of(east: float, north: float) -> str:
    for name, x, y, radius in CENTRES:
        if math.hypot(east - x, north - y) <= radius:
            return name
    return REST


def compared(survey: tetti.Survey, game, glazed, rings) -> dict | None:
    """The game against the survey over one footprint: straight, and through the glass of the survey."""
    frame = survey.window(rings[0])
    if frame is None:
        return None
    where, east, north = frame
    inside = tetti.within(rings, east, north)
    measured, built, models = survey.heights[where], game[where], survey.model[where]
    seen = inside & ~numpy.isnan(measured) & ~numpy.isnan(built)
    if seen.sum() < FEWEST:
        return None
    which = int(numpy.bincount(models[seen].astype(numpy.int64) + 1).argmax()) - 1
    fine = (survey.cells[which] if 0 <= which < len(survey.cells) else 2.0) <= tetti.FINE_CELL
    deep = seen & (tetti.from_the_walls(rings, east, north) >= INSET[0 if fine else 1]) & ~survey.trees[where]
    if deep.sum() < FEWEST:
        return None
    off = (built[deep] - measured[deep]).astype(numpy.float64)
    fair = (glazed[where][deep] - measured[deep]).astype(numpy.float64)
    return {
        "celle": int(deep.sum()),
        "rilievo": which,
        "gioco_m": round(float(numpy.median(built[deep])), 1),
        "misurato_m": round(float(numpy.median(measured[deep])), 1),
        "scarto_medio": round(float(off.mean()), 2),
        "scarto_assoluto": round(float(numpy.abs(off).mean()), 2),
        "stesso_vetro_medio": round(float(fair.mean()), 2),
        "stesso_vetro_assoluto": round(float(numpy.abs(fair).mean()), 2),
        "scarto_massimo": round(float(numpy.percentile(numpy.abs(off), 95.0)), 1),
        "parte_sbagliata": round(float((numpy.abs(off) > WRONG).mean()), 2),
    }


def by_survey(survey: tetti.Survey, bodies: list[dict]) -> list[str]:
    """How far the game is from each of the surveys, on the bodies each of them measured: a fine survey
    and one seen through frosted glass do not find the same faults."""
    lines = ["| rilievo | celle | corpi | scarto mediano | col segno | oltre 2 m | oltre 4 m | tetto che sbaglia di più di 2 m |", "|---|---|---|---|---|---|---|---|"]
    for which, told in enumerate(survey.models):
        here = [body for body in bodies if body["rilievo"] == which]
        if not here:
            continue
        whole = sum(body["area"] for body in here)
        wrong = sum(body["area"] * body["parte_sbagliata"] for body in here)
        lines.append(
            f"| {told.get('nome', which)} | {survey.cells[which]:.0f} m | {len(here)} | {numpy.median([body['scarto_assoluto'] for body in here]):.2f} m | {numpy.median([body['scarto_medio'] for body in here]):+.2f} m"
            f" | {sum(body['scarto_assoluto'] > 2.0 for body in here)} | {sum(body['scarto_assoluto'] > 4.0 for body in here)} | {wrong / max(whole, 1):.1%} |"
        )
    return lines


def score(told: dict) -> int:
    """From 0 (the game is as the survey) to 100: what the survey app sorts by."""
    return round(min(100.0, 12.0 * told["scarto_assoluto"] + 50.0 * told["parte_sbagliata"]))


def volumes(survey: tetti.Survey, covered) -> list[dict]:
    """What the survey sees standing where the map has no building: each with its middle, area and height."""
    tall = (numpy.nan_to_num(survey.heights, nan=0.0) >= VOLUME[0]) & ~covered & ~survey.trees
    labels = numpy.zeros(tall.shape, dtype=numpy.int32)
    found: list[dict] = []
    rows, columns = tall.shape
    for start_row, start_column in zip(*numpy.nonzero(tall)):
        if labels[start_row, start_column]:
            continue
        label = len(found) + 1
        labels[start_row, start_column] = label
        stack, cells = [(int(start_row), int(start_column))], []
        while stack:
            row, column = stack.pop()
            cells.append((row, column))
            for next_row, next_column in ((row - 1, column), (row + 1, column), (row, column - 1), (row, column + 1)):
                if 0 <= next_row < rows and 0 <= next_column < columns and tall[next_row, next_column] and not labels[next_row, next_column]:
                    labels[next_row, next_column] = label
                    stack.append((next_row, next_column))
        area = len(cells) * survey.step_x * survey.step_y
        row = sum(cell[0] for cell in cells) / len(cells)
        column = sum(cell[1] for cell in cells) / len(cells)
        east, north = survey.west + (column + 0.5) * survey.step_x, survey.north - (row + 0.5) * survey.step_y
        heights = [float(survey.heights[cell]) for cell in cells]
        found.append({"centro": tetti.geo(east, north), "area": round(area), "altezza_m": round(float(numpy.median(heights)), 1), "zona": centre_of(east, north)})
    return sorted((volume for volume in found if volume["area"] >= VOLUME[1]), key=lambda volume: -volume["area"])


def main() -> None:
    arguments = sys.argv[1:]
    above = pathlib.Path(arguments[arguments.index("--dall-alto") + 1]) if "--dall-alto" in arguments else ROOT / "target" / "dall-alto"
    out = pathlib.Path(arguments[arguments.index("--uscita") + 1]) if "--uscita" in arguments else above
    survey = tetti.Survey(pathlib.Path(arguments[arguments.index("--altezze") + 1])) if "--altezze" in arguments else tetti.Survey()
    game = model(above / "modello.json.gz", survey)
    glazed = through_the_glass(survey, game)
    whole = tetti.outlines()
    keys = sorted(whole)
    boxes = {key: (min(x for x, _ in whole[key][0]), min(y for _, y in whole[key][0]), max(x for x, _ in whole[key][0]), max(y for _, y in whole[key][0])) for key in keys}

    def parent(east: float, north: float) -> str | None:
        for key in keys:
            west, south, right, top = boxes[key]
            if west <= east <= right and south <= north <= top and tetti.within(whole[key], numpy.array([east]), numpy.array([north]))[0]:
                return key
        return None

    listed = json.loads((above / "edifici.json").read_text(encoding="utf-8"))["edifici"]
    covered = numpy.zeros(survey.heights.shape, dtype=bool)
    bodies, unseen, uncompared = [], [], 0
    for body in listed:
        rings = [[tetti.plan(lat, lon) for lat, lon in ring] for ring in [body["contorno"], *body.get("cortili", [])]]
        frame = survey.window(rings[0], 3)
        if frame is not None:
            where, east, north = frame
            # A coarse survey spreads a wall two metres out: that is not a volume of its own.
            covered[where] |= tetti.within(rings, east, north) | (tetti.from_the_walls(rings, east, north) <= 2.5)
        told = compared(survey, game, glazed, rings)
        east, north = tetti.middle(rings[0])
        if told is None:
            uncompared += 1
            continue
        told.update({"id": parent(east, north) or body["id"], "corpo": body["id"], "nome": body.get("nome", ""), "centro": tetti.geo(east, north), "area": round(tetti.area(rings)), "zona": centre_of(east, north), "tetto": body.get("tetto", ""), "altezza": body.get("altezza", "")})
        told["punteggio"] = score(told)
        if told["misurato_m"] < NOTHING and told["gioco_m"] >= NOTHING:
            unseen.append(told)
        bodies.append(told)
    bodies.sort(key=lambda told: (-told["punteggio"], -told["area"]))
    # For the survey app: one score for each building of the map, that of its bodies weighed by their area.
    by_building: dict[str, list[dict]] = {}
    for told in bodies:
        by_building.setdefault(told["id"], []).append(told)
    buildings = {
        key: {
            "punteggio": round(sum(told["punteggio"] * told["area"] for told in parts) / max(1, sum(told["area"] for told in parts))),
            "peggiore": max(told["punteggio"] for told in parts),
            "corpi": len(parts),
            "zona": parts[0]["zona"],
        }
        for key, parts in sorted(by_building.items())
    }
    extra = volumes(survey, covered)
    out.mkdir(parents=True, exist_ok=True)
    (out / "controllo-modello.json").write_text(
        json.dumps(
            {
                "versione": 1,
                "che cosa": "il mondo generato contro il modello delle superfici della Regione Emilia-Romagna: scarti d'altezza per edificio; punteggio da 0 (uguale) a 100",
                "fonte": survey.source,
                "licenza": survey.licence,
                "altezze_scaricate": survey.taken,
                "edifici": buildings,
                "corpi": bodies,
                "senza_riscontro_nel_rilievo": unseen,
                "volumi_senza_edificio": extra,
            },
            ensure_ascii=False,
            indent=1,
        )
        + "\n",
        encoding="utf-8",
    )
    lines = [
        "# Controllo del modello contro il rilievo della Regione",
        "",
        f"Fonte: {survey.source} (altezze scaricate il {survey.taken}; {survey.licence}).",
        "Il gioco è confrontato cella per cella (1 m) con l'altezza sul suolo misurata dall'alto, sulle celle",
        f"lontane dai muri ({INSET[0]:g} m col laser a 1 m, {INSET[1]:g} m col modello del 2008). Scarti in metri; «medio» ha il segno",
        f"(positivo: il gioco è più alto del vero); «sbagliata» è la parte del tetto che differisce di più di {WRONG:g} m;",
        "il punteggio va da 0 a 100 (12 punti per metro di scarto assoluto, 50 per un tetto tutto sbagliato).",
        "",
        f"Corpi confrontati: {len(bodies)} su {len(listed)} ({uncompared} troppo piccoli o senza rilievo).",
        f"Attraverso lo stesso vetro (il modello del 2008 sparge ogni quota attorno su una campana di {GLASS:g} m: qui il gioco è sfocato allo stesso modo prima del confronto): scarto assoluto mediano {numpy.median([told['stesso_vetro_assoluto'] for told in bodies]):.2f} m, segno mediano {numpy.median([told['stesso_vetro_medio'] for told in bodies]):+.2f} m; oltre i 2 m: {sum(told['stesso_vetro_assoluto'] > 2.0 for told in bodies)}.",
        f"Letto dritto: scarto assoluto mediano {numpy.median([told['scarto_assoluto'] for told in bodies]):.2f} m; corpi che sbagliano di più di 2 m in media: {sum(told['scarto_assoluto'] > 2.0 for told in bodies)}, di più di 4: {sum(told['scarto_assoluto'] > 4.0 for told in bodies)}.",
        "",
        *by_survey(survey, bodies),
        "",
    ]
    for name in [centre[0] for centre in CENTRES] + [REST]:
        here = [told for told in bodies if told["zona"] == name]
        lines += [f"## {name}", "", f"{len(here)} corpi confrontati; i peggiori:", "", "| punti | edificio | corpo (lat, lon) | m² | gioco | vero | medio | assoluto | massimo | sbagliata | tetto |", "|---|---|---|---|---|---|---|---|---|---|---|"]
        for told in here[:LISTED]:
            lines.append(
                f"| {told['punteggio']} | `{told['id']}`{' ' + told['nome'] if told['nome'] else ''} | {told['centro'][0]}, {told['centro'][1]} | {told['area']} | {told['gioco_m']} | {told['misurato_m']} | {told['scarto_medio']:+.1f} | {told['scarto_assoluto']} | {told['scarto_massimo']} | {told['parte_sbagliata']:.0%} | {told['tetto']} |"
            )
        lines.append("")
    lines += ["## Edifici della mappa senza riscontro nel rilievo", "", f"Il rilievo vede meno di {NOTHING:g} m dove il gioco costruisce: demoliti, tettoie, o disegnati fuori posto.", ""]
    lines += [f"- `{told['id']}` ({told['zona']}): {told['area']} m² a {told['centro'][0]}, {told['centro'][1]}; gioco {told['gioco_m']} m, rilievo {told['misurato_m']} m" for told in unseen[:60]] or ["- nessuno"]
    lines += ["", "## Volumi del rilievo senza edificio nella mappa", "", f"Alti almeno {VOLUME[0]:g} m e larghi almeno {VOLUME[1]:g} m², fuori da ogni contorno e non verdi nella fotografia (ma un albero spoglio,", "un ponte, un monumento o una gru ci finiscono lo stesso: vanno guardati).", ""]
    lines += [f"- {volume['zona']}: {volume['area']} m², {volume['altezza_m']} m, a {volume['centro'][0]}, {volume['centro'][1]}" for volume in extra[:60]] or ["- nessuno"]
    (out / "controllo-modello.md").write_text("\n".join(lines) + "\n", encoding="utf-8")
    print(f"{len(bodies)} corpi confrontati, {len(unseen)} senza riscontro, {len(extra)} volumi senza edificio; scritti {out / 'controllo-modello.json'} e {out / 'controllo-modello.md'}")


if __name__ == "__main__":
    main()
