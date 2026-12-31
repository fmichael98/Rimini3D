#!/usr/bin/env python3
"""Fotografie dall'alto a tutta risoluzione di pochi luoghi, dai servizi della Regione Emilia-Romagna.

L'istantanea di tutta la città (`istantanea_regione.py --foto`) ha un punto al metro: basta per il
colore di un tetto, non per il disegno di una piazza. Qui si prende, per i luoghi elencati in
`data/regione/dettagli.json`, l'ortofoto dei voli della Regione alla sua risoluzione (20 cm), una
richiesta per luogo: `data/regione/dettagli/<nome>.jpg`, con accanto il `.json` che dice dove sta,
da quale servizio viene e con quali diritti dichiarati.

Le immagini servono a chi lavora alla mappa per misurare (fasce di una pavimentazione, aiuole,
stalli): il gioco non le mostra. Dati aperti della Regione: va citata la fonte (vedi `docs/DATI.md`).

Uso (da un computer collegato, o dal flusso «Dettagli Regione»):  python3 scripts/dettagli_regione.py
"""

from __future__ import annotations

import datetime
import io
import json
import math
import sys
import urllib.error
import urllib.parse

import istantanea_regione as regione

LIST = regione.OUT / "dettagli.json"
OUT = regione.OUT / "dettagli"
# No picture larger than this on a side: a place, not a quarter of the town.
LARGEST = 2400


def taken(name: str, box: dict) -> bool:
    """Saves the photograph of one place at the resolution of the flight. Says whether it came."""
    from PIL import Image  # noqa: PLC0415

    west, south, east, north = (float(box[key]) for key in ("ovest", "sud", "est", "nord"))
    for service in regione.PHOTOS:
        facts = regione.described(service)
        if facts is None:
            continue
        rights = " ".join(str(facts.get("copyrightText") or "").split())
        if any(word in rights.lower() for word in ("ristrett", "riservat", "non commerc", "vietat")):
            regione.say(f"    non presa: il servizio dichiara diritti che non sono dati aperti ({rights[:160]})")
            continue
        # Square cells in degrees, as the services draw them (see `picture` in the other script):
        # the cell of the flight, north to south, and as many columns as the box is wide.
        metres = float(facts.get("pixelSizeY") or 0.2)
        step = metres / 110_950.0 if metres > 1e-3 else float(facts.get("pixelSizeY"))
        rows = math.ceil((north - south) / step)
        columns = math.ceil((east - west) / step)
        if max(rows, columns) > LARGEST:
            regione.say(f"    {name}: {columns} x {rows} punti sono troppi per un dettaglio (al più {LARGEST} per lato)")
            return False
        asked_box = (west, north - rows * step, west + columns * step, north)
        asked = {
            "bbox": ",".join(f"{value:.9f}" for value in asked_box),
            "bboxSR": 4326,
            "imageSR": 4326,
            "size": f"{columns},{rows}",
            "adjustAspectRatio": "false",
            "format": "jpg",
            "compressionQuality": 92,
            "interpolation": "RSP_BilinearInterpolation",
        }
        address = f"{regione.REST}/{service}/ImageServer/exportImage"
        try:
            told = json.loads(regione.fetch(f"{address}?{urllib.parse.urlencode({**asked, 'f': 'json'})}", timeout=240))
            extent = told.get("extent") or {}
            drawn = tuple(float(extent[key]) for key in ("xmin", "ymin", "xmax", "ymax"))
            reference = extent.get("spatialReference") or {}
            if 4326 not in (reference.get("wkid"), reference.get("latestWkid")) or max(abs(a - b) for a, b in zip(drawn, asked_box)) > 5e-6:
                raise ValueError(f"il servizio disegna un riquadro diverso da quello chiesto: {json.dumps(extent)[:200]}")
            raw = regione.fetch(f"{address}?{urllib.parse.urlencode({**asked, 'f': 'image'})}", timeout=240)
            picture = Image.open(io.BytesIO(raw)).convert("RGB")
        except (urllib.error.URLError, TimeoutError, ValueError, OSError, KeyError, TypeError) as error:
            regione.say(f"    non scaricata: {error}")
            continue
        if picture.size != (columns, rows):
            regione.say(f"    non presa: arrivata di {picture.size}, chiesta di {(columns, rows)}")
            continue
        OUT.mkdir(parents=True, exist_ok=True)
        picture.save(OUT / f"{name}.jpg", format="JPEG", quality=90, subsampling=0)
        (OUT / f"{name}.json").write_text(
            json.dumps(
                {
                    "fonte": regione.SOURCE,
                    "prodotto": "ortofoto a colori, alla risoluzione del volo",
                    "che cosa": box.get("che cosa", ""),
                    "servizio": f"{regione.REST}/{service}/ImageServer",
                    "nome": service,
                    **regione.said(facts),
                    "licenza": "dati aperti della Regione Emilia-Romagna: citare la fonte (CC BY 4.0, come dichiarato per i voli della Regione)",
                    "scaricato": datetime.datetime.now(datetime.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
                    # First pixel: north-west corner; rows go south, columns go east.
                    "ovest": asked_box[0],
                    "sud": asked_box[1],
                    "est": asked_box[2],
                    "nord": asked_box[3],
                    "colonne": columns,
                    "righe": rows,
                },
                ensure_ascii=False,
                indent=1,
            )
            + "\n",
            encoding="utf-8",
        )
        regione.say(f"    {name}: presa da {service}, {columns} x {rows} punti di {metres:g} m")
        return True
    return False


def main() -> None:
    places = json.loads(LIST.read_text(encoding="utf-8"))
    regione.say(f"Dettagli dai servizi cartografici della Regione Emilia-Romagna, {datetime.date.today().isoformat()}")
    missing = []
    for name, box in places.items():
        if (OUT / f"{name}.jpg").exists() and "--di-nuovo" not in sys.argv:
            regione.say(f"  {name}: già nella repo (per rifarlo: --di-nuovo)")
            continue
        regione.say(f"  {name}:")
        if not taken(name, box):
            missing.append(name)
    if regione.GONE or missing:
        sys.exit(f"non sono arrivati: {', '.join(missing) or 'i servizi hanno smesso di rispondere'}")


if __name__ == "__main__":
    main()
