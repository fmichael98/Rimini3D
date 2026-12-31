#!/usr/bin/env python3
"""La città fotografata dall'alto nell'infrarosso, dallo stesso volo dell'ortofoto (Regione Emilia-Romagna).

Una foglia viva è scura nel rosso e chiarissima nell'infrarosso; un tetto, l'asfalto, un'auto verde o
un prato secco no. Il volo 2023-24 della Regione ha quattro bande, e il servizio `RER2023_24_NIR` dà le
tre che mancano all'ortofoto a colori: infrarosso, rosso, verde (nell'immagine stanno al posto di rosso,
verde, blu: le piante si vedono rosse). Da qui l'indice di vegetazione, punto per punto:

    ndvi = (infrarosso - rosso) / (infrarosso + rosso)

Dati aperti, CC BY 4.0 (scheda «Ortofoto RER 2023-24 NIR» del geoportale: vedi `docs/FONTI.md`). Il volo è
fatto con poche foglie: verdi e vivi sono i sempreverdi e i prati; un platano spoglio non si vede. Che cosa
è albero e che cosa è prato lo dice poi l'altezza (`scripts/vegetazione_regione.py`).

Che cosa salva, in `data/regione/`:

* `infrarosso.jpg` + `.json`            tutta la città, un punto al metro, punto per punto sopra
                                        `ortofoto.jpg`;
* `vegetazione.json.gz`                 dove c'è foglia viva e quanto, un punto ogni mezzo metro (dalla
                                        stessa fotografia, presa a mezzo metro): 0 niente, 1 poca, 2 molta,
                                        3 fitta;
* `infrarosso/<luogo>.jpg` + `.json`    i luoghi `verde-*` di `dettagli.json`, alla risoluzione del volo
                                        (20 cm), punto per punto sopra `dettagli/<luogo>.jpg`.

Quanto ci si può fidare, misurato sui contorni del database topografico (`dbtr-*.json.gz`): sopra 0,1
stanno il 71% dei punti delle aree verdi e l'1,2% dei tetti (i giardini pensili e le chiome che vi
sporgono). Un punto troppo scuro (in ombra) non dice niente e resta 0.

Uso (da un computer collegato, o dal flusso «Infrarosso Regione»):  python3 scripts/infrarosso_regione.py
[--di-nuovo]. Servono numpy, scipy e Pillow. Se il servizio chiude la porta, ciò che è già arrivato resta.
"""

from __future__ import annotations

import datetime
import io
import json
import math
import pathlib
import sys
import urllib.error
import urllib.parse

import istantanea_regione as regione

# A generic name: a service has no need to know whose map this is.
regione.USER_AGENT = "open-data-map-client/0.1"
SERVICE = "public/RER2023_24_NIR"
LICENCE = "CC BY 4.0: Regione Emilia-Romagna, Ortofoto RER 2023-24 NIR (va citata la fonte)"
PLACES = regione.OUT / "dettagli.json"
OUT = regione.OUT / "infrarosso"
# One point of the whole town, in metres: as it is asked, and as the picture is kept.
STEP, KEPT = 0.5, 1.0
# From which index a point is alive, and how much: measured on lawns, crowns and roofs of the town.
LEVELS = (0.1, 0.2, 0.3)
# Darker than this (out of 255) a point is in the shade, and its index is only noise.
SHADE = 40.0
AGAIN = "--di-nuovo" in sys.argv


def picture(box: regione.Box, rows: int, columns: int):
    """The three bands over a box, as the service draws them; the box must come back as it was asked."""
    from PIL import Image  # noqa: PLC0415

    west, south, east, north = box[1], box[0], box[3], box[2]
    asked = {
        "bbox": f"{west:.9f},{south:.9f},{east:.9f},{north:.9f}",
        "bboxSR": 4326,
        "imageSR": 4326,
        "size": f"{columns},{rows}",
        "adjustAspectRatio": "false",
        "format": "jpg",
        "compressionQuality": 92,
        "interpolation": "RSP_BilinearInterpolation",
    }
    address = f"{regione.REST}/{SERVICE}/ImageServer/exportImage"
    told = json.loads(regione.fetch(f"{address}?{urllib.parse.urlencode({**asked, 'f': 'json'})}", timeout=240))
    extent = told.get("extent") or {}
    drawn = tuple(float(extent[key]) for key in ("xmin", "ymin", "xmax", "ymax"))
    if max(abs(a - b) for a, b in zip(drawn, (west, south, east, north))) > 5e-6:
        raise ValueError(f"il servizio disegna un riquadro diverso da quello chiesto: {json.dumps(extent)[:200]}")
    raw = regione.fetch(f"{address}?{urllib.parse.urlencode({**asked, 'f': 'image'})}", timeout=240)
    opened = Image.open(io.BytesIO(raw)).convert("RGB")
    if opened.size != (columns, rows):
        raise ValueError(f"arrivata di {opened.size}, chiesta di {(columns, rows)}")
    regione.say(f"    {columns} x {rows} punti, {len(raw)} byte")
    return opened


def kept(opened, target: pathlib.Path, facts: dict, box: regione.Box, what: str, step: float) -> None:
    """Saves a picture with its papers beside it."""
    target.parent.mkdir(parents=True, exist_ok=True)
    opened.save(target, format="JPEG", quality=88, subsampling=0)
    target.with_suffix(".json").write_text(
        json.dumps(
            {
                "fonte": regione.SOURCE,
                "prodotto": "ortofoto nell'infrarosso: le bande sono infrarosso, rosso, verde",
                "che cosa": what,
                "servizio": f"{regione.REST}/{SERVICE}/ImageServer",
                "nome": SERVICE,
                **regione.said(facts),
                "licenza": LICENCE,
                "scaricato": datetime.datetime.now(datetime.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
                # First pixel: north-west corner; rows go south, columns go east.
                "ovest": box[1],
                "sud": box[0],
                "est": box[3],
                "nord": box[2],
                "colonne": opened.width,
                "righe": opened.height,
                "passo_m": step,
            },
            ensure_ascii=False,
            indent=1,
        )
        + "\n",
        encoding="utf-8",
    )
    regione.say(f"    salvata {target.relative_to(regione.ROOT)} ({target.stat().st_size} byte)")


def alive(square, box: regione.Box) -> None:
    """Saves where there are living leaves, and how thick, from the picture of the whole town."""
    import numpy  # noqa: PLC0415
    from scipy import ndimage  # noqa: PLC0415

    bands = numpy.asarray(square, dtype=numpy.float32)
    index = (bands[..., 0] - bands[..., 1]) / numpy.maximum(bands[..., 0] + bands[..., 1], 1.0)
    index[bands.mean(axis=2) < SHADE] = -1.0
    # A leaf alone is noise: each point takes the middle value of the nine around it.
    levels = numpy.digitize(ndimage.median_filter(index, 3), LEVELS).astype(numpy.uint8)
    regione.save(
        "vegetazione.json.gz",
        {
            "fonte": regione.SOURCE,
            "prodotto": "foglia viva vista dall'alto (indice di vegetazione), volo 2023-24 con poche foglie: sempreverdi e prati",
            "servizio": f"{regione.REST}/{SERVICE}/ImageServer",
            "licenza": LICENCE,
            "scaricato": datetime.datetime.now(datetime.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
            "livelli": {"0": f"sotto {LEVELS[0]}: niente di vivo, o in ombra", "1": f"da {LEVELS[0]}", "2": f"da {LEVELS[1]}", "3": f"da {LEVELS[2]}: fitto"},
            # First point: north-west corner; rows go south, columns go east.
            "ovest": box[1],
            "nord": box[2],
            "est": box[3],
            "sud": box[0],
            "colonne": square.width,
            "righe": square.height,
            "passo_m": STEP,
            # Stretches along the rows: level, how many points, level, how many…
            "a_tratti": regione.runs(levels),
        },
    )
    shares = ", ".join(f"{level}: {float((levels == level).mean()):.1%}" for level in range(4))
    regione.say(f"    foglia viva, livello per livello: {shares}")


def town(facts: dict) -> None:
    """The whole town, over the same area as `ortofoto.jpg`."""
    from PIL import Image  # noqa: PLC0415

    south, west, north, east = regione.grown(*regione.area(), regione.MARGIN)
    # Two points for each of the photograph in colours.
    high = 2 * round((north - south) * 111_320.0 / KEPT)
    wide = 2 * round((east - west) * 111_320.0 * math.cos(math.radians((south + north) / 2)) / KEPT)
    # Square points in degrees, as the services draw them; then brought to square points in metres.
    step = (north - south) / high
    columns = math.ceil((east - west) / step)
    whole = picture((south, west, north, west + columns * step), high, columns)
    share = (east - west) / (columns * step)
    square = whole.resize((wide, high), Image.Resampling.BOX, box=(0, 0, whole.width * share, whole.height))
    alive(square, (south, west, north, east))
    kept(square.resize((wide // 2, high // 2), Image.Resampling.BOX), regione.OUT / "infrarosso.jpg", facts, (south, west, north, east), "tutta la città", KEPT)


def main() -> None:
    regione.say(f"Infrarosso dai servizi cartografici della Regione Emilia-Romagna, {datetime.date.today().isoformat()}")
    missing = []
    wanted = {name: box for name, box in json.loads(PLACES.read_text(encoding="utf-8")).items() if name.startswith("verde-")}
    if not AGAIN and all((OUT / f"{name}.jpg").exists() for name in wanted) and (regione.OUT / "infrarosso.jpg").exists():
        # Nothing to ask: a flow restarted by a merge must not knock at the service.
        regione.say("  tutto già nella repo (per rifarlo: --di-nuovo)")
        return
    facts = regione.described(SERVICE)
    if facts is None:
        raise SystemExit("il servizio non risponde")
    for name in ["", *wanted]:
        target = OUT / f"{name}.jpg" if name else regione.OUT / "infrarosso.jpg"
        if target.exists() and not AGAIN:
            regione.say(f"  {name or 'tutta la città'}: già nella repo (per rifarla: --di-nuovo)")
            continue
        regione.say(f"  {name or 'tutta la città'}:")
        try:
            if name:
                # The very box and size of the photograph in colours, so that the two lie one on the other.
                like = json.loads((regione.OUT / "dettagli" / f"{name}.json").read_text(encoding="utf-8"))
                box = (like["sud"], like["ovest"], like["nord"], like["est"])
                kept(picture(box, like["righe"], like["colonne"]), target, facts, box, wanted[name].get("che cosa", ""), 0.2)
            else:
                town(facts)
        except (urllib.error.URLError, TimeoutError, ValueError, OSError, KeyError, TypeError) as error:
            regione.say(f"    non scaricata: {error}")
            missing.append(name or "tutta la città")
    if missing:
        sys.exit(f"non sono arrivate: {', '.join(missing)}")


if __name__ == "__main__":
    main()
