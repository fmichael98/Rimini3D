#!/usr/bin/env python3
"""Le rive dell'acqua, quota per quota ogni mezzo metro, dal laser della Regione Emilia-Romagna.

Il terreno che il gioco usa (`terreno.json.gz`) ha un punto ogni due metri: basta per una strada, non per
una banchina, il ciglio di un argine o la gradinata della piazza sull'Acqua, che stanno in mezzo metro.
Lo stesso rilievo (laser 2023-24, `DtmRER2023_24`, CC BY 4.0) ha celle di mezzo metro: qui se ne prende
solo una striscia attorno all'acqua della mappa, `REACH` metri di qua e di là. Il resto non serve e
peserebbe trenta megabyte.

È un modello del **suolo**: ponti, case e alberi sono tolti (sotto un ponte la quota è riportata da riva a
riva). Dove c'è acqua il laser vede il pelo dell'acqua del giorno del volo, non il fondo.

Salva `data/regione/rive.json.gz`: quote sul mare in centimetri, riga per riga, come `terreno.json.gz`, e
niente (`null`) fuori dalla striscia. Uso (da un computer collegato, o dal flusso «Rive Regione»):
`python3 scripts/rive_regione.py [--di-nuovo]`. Servono numpy, scipy e Pillow.
"""

from __future__ import annotations

import gzip
import json
import math
import sys
import urllib.error

import istantanea_regione as regione

# A generic name: a service has no need to know whose map this is.
regione.USER_AGENT = "open-data-map-client/0.1"
SERVICE = "public/DtmRER2023_24"
OUT = regione.OUT / "rive.json.gz"
STEP = 0.5
# How far from the water the strip goes, in metres.
REACH = 35.0


def waters(box: regione.Box) -> list[list[tuple[float, float]]]:
    """The outlines of the water of the map, as (lon, lat)."""
    with gzip.open(regione.BUILDINGS, "rt", encoding="utf-8") as packed:
        elements = json.load(packed)["elements"]
    rings = []
    for element in elements:
        if (element.get("tags") or {}).get("natural") != "water":
            continue
        parts = [element.get("geometry")] if element.get("geometry") else [one.get("geometry") for one in element.get("members", []) if one.get("role") == "outer"]
        rings += [[(point["lon"], point["lat"]) for point in part if point] for part in parts if part]
    return [ring for ring in rings if any(box[0] <= lat <= box[2] and box[1] <= lon <= box[3] for lon, lat in ring)]


def main() -> None:
    import numpy  # noqa: PLC0415
    from scipy import ndimage  # noqa: PLC0415

    if OUT.exists() and "--di-nuovo" not in sys.argv:
        print("già nella repo (per rifarlo: --di-nuovo)")
        return
    area = regione.area()
    rings = waters(area)
    lat = (area[0] + area[2]) / 2
    north, east = 111_320.0, 111_320.0 * math.cos(math.radians(lat))
    inside = [point for ring in rings for point in ring if area[1] <= point[0] <= area[3] and area[0] <= point[1] <= area[2]]
    # The canal leaves the area: the strip stops where the map stops.
    box = (
        max(area[0], min(point[1] for point in inside) - REACH / north),
        max(area[1], min(point[0] for point in inside) - REACH / east),
        min(area[2], max(point[1] for point in inside) + REACH / north),
        min(area[3], max(point[0] for point in inside) + REACH / east),
    )
    rows, columns = round((box[2] - box[0]) * north / STEP), round((box[3] - box[1]) * east / STEP)
    regione.say(f"Rive dal laser 2023-24 della Regione: {len(rings)} acque, riquadro di {columns} x {rows} celle di {STEP} m")
    water = numpy.zeros((rows, columns), dtype=bool)
    for ring in rings:
        regione.inside_rings([ring], box, columns, rows, water)
    strip = ndimage.distance_transform_edt(~water) * STEP <= REACH
    facts = regione.described(SERVICE)
    if facts is None:
        raise SystemExit("il servizio non risponde")
    whole = numpy.full((rows, columns), numpy.nan, dtype=numpy.float32)
    try:
        for top in range(0, rows, regione.WIDEST):
            for left in range(0, columns, regione.WIDEST):
                high, wide = min(regione.WIDEST, rows - top), min(regione.WIDEST, columns - left)
                if not strip[top : top + high, left : left + wide].any():
                    continue
                piece = (
                    box[2] - (box[2] - box[0]) * (top + high) / rows,
                    box[1] + (box[3] - box[1]) * left / columns,
                    box[2] - (box[2] - box[0]) * top / rows,
                    box[1] + (box[3] - box[1]) * (left + wide) / columns,
                )
                whole[top : top + high, left : left + wide] = regione.picture(SERVICE, piece, wide, high, smooth=False)
    except (urllib.error.URLError, TimeoutError, ValueError, OSError) as error:
        raise SystemExit(f"non scaricato, niente di salvato: {error}") from error
    whole[(whole < regione.GROUND_RANGE[0]) | (whole > regione.GROUND_RANGE[1]) | ~strip] = numpy.nan
    seen = float((~numpy.isnan(whole[strip])).mean())
    if seen < 0.9:
        raise SystemExit(f"il rilievo copre solo il {seen:.0%} della striscia: niente di salvato")
    regione.save(
        OUT.name,
        {
            **regione.header("quote del suolo attorno all'acqua, sul livello del mare", [{"servizio": f"{regione.REST}/{SERVICE}/ImageServer", "nome": SERVICE, **regione.said(facts)}]),
            "licenza": "CC BY 4.0: Regione Emilia-Romagna, DTM 0,5 x 0,5 m RER 2023-24 (va citata la fonte)",
            # First cell: north-west corner; rows go south, columns go east.
            "ovest": box[1],
            "nord": box[2],
            "est": box[3],
            "sud": box[0],
            "colonne": columns,
            "righe": rows,
            "passo_m": STEP,
            "striscia_m": REACH,
            "quote_cm": regione.whole_numbers(whole, 100.0),
        },
    )
    regione.say(f"  nella striscia: dal {numpy.nanpercentile(whole, 2):.2f} (2%) al {numpy.nanpercentile(whole, 98):.2f} m (98%)")


if __name__ == "__main__":
    main()
