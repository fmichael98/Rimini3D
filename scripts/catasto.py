#!/usr/bin/env python3
"""Le particelle del catasto dentro pochi riquadri, dal servizio WFS dell'Agenzia delle Entrate.

In centro la mappa disegna un isolato intero come un solo edificio; il catasto ne disegna le
particelle, cioè (quasi sempre) le case. Qui si prendono, per i riquadri elencati in
`data/catasto/riquadri.json`, le particelle della cartografia catastale (dati aperti, CC BY 4.0: va
citata la fonte, vedi `docs/CREDITI.md`): `data/catasto/<nome>.json.gz`, con dentro da quale
servizio vengono, ciò che il servizio dichiara di sé, la data, e per ogni particella il suo
identificativo e i suoi anelli in latitudine e longitudine (ETRF2000).

Poche richieste e piccole: un riquadro è un centro (qualche isolato), tagliato in celle di 150 m,
con una pausa fra una richiesta e l'altra. Una cella che il servizio rifiuta («Richiesta non
valida»: succede dove le particelle sono fitte) è richiesta in quattro quarti, al più due volte.
Un quarto di quarto (una trentina di metri) ancora rifiutato resta un buco: lo si scrive nel file
(`celle_rifiutate`) e nel rapporto, e il resto del riquadro si tiene. Se il servizio chiude la
porta, o i buchi sono più di un quarto del riquadro, lo script esce con errore e non salva niente:
non insiste.

Uso (da un computer collegato, o dal flusso «Catasto»):  python3 scripts/catasto.py [--di-nuovo]
"""

from __future__ import annotations

import datetime
import gzip
import json
import math
import pathlib
import sys
import time
import urllib.error
import urllib.parse
import urllib.request
import xml.etree.ElementTree as ET

ROOT = pathlib.Path(__file__).resolve().parent.parent
OUT = ROOT / "data" / "catasto"
LIST = OUT / "riquadri.json"
REPORT = OUT / "rapporto.txt"
WFS = "https://wfs.cartografia.agenziaentrate.gov.it/inspire/wfs/owfs01.php"
LAYER = "CP:CadastralParcel"
SOURCE = "Agenzia delle Entrate, cartografia catastale (servizio WFS INSPIRE delle particelle)"
LICENCE = "CC BY 4.0: dati aperti dell'Agenzia delle Entrate, va citata la fonte"
# ETRF2000 in degrees: the system the cadastre publishes in. Its axes are latitude, longitude.
CRS = "urn:ogc:def:crs:EPSG::6706"
# A box is cut into cells no wider than this, in metres: the service is for looking at a place.
CELL = 150.0
# No box wider than this, in metres: a centre, not the town.
WIDEST = 700.0
# Seconds between two requests.
PAUSE = 2.0
# More than this in one answer and the answer may have been cut short.
MANY = 900
# A cell the service refuses is asked again in four quarters, and those once more: no further.
DEEPEST = 2
# No more requests than this for one box.
MOST_REQUESTS = 40
# No more of a box than this may be missing because the service refuses it.
MOST_MISSING = 0.25

LINES: list[str] = []


def say(text: str) -> None:
    print(text, flush=True)
    LINES.append(text)


def fetch(params: dict[str, str]) -> bytes:
    address = f"{WFS}?{urllib.parse.urlencode(params)}"
    request = urllib.request.Request(address, headers={"User-Agent": "rimini-mappa (flusso Catasto, dati aperti)"})
    with urllib.request.urlopen(request, timeout=120) as answer:
        return answer.read()


def local(tag: str) -> str:
    return tag.rsplit("}", 1)[-1]


def texts(element: ET.Element, name: str) -> list[str]:
    return [" ".join((child.text or "").split()) for child in element.iter() if local(child.tag) == name and (child.text or "").strip()]


def described() -> dict:
    """What the service says of itself: read once, written into every file and into the report."""
    raw = fetch({"service": "WFS", "request": "GetCapabilities"})
    root = ET.fromstring(raw)
    first = lambda name: next(iter(texts(root, name)), "")  # noqa: E731
    layers = []
    for layer in root.iter():
        if local(layer.tag) != "FeatureType":
            continue
        layers.append({"nome": next(iter(texts(layer, "Name")), ""), "sistemi": texts(layer, "DefaultCRS") + texts(layer, "DefaultSRS") + texts(layer, "OtherCRS") + texts(layer, "OtherSRS")})
    limits = {}
    for constraint in root.iter():
        if local(constraint.tag) == "Constraint" and constraint.get("name"):
            limits[constraint.get("name")] = "; ".join(texts(constraint, "DefaultValue") + texts(constraint, "Value"))
    facts = {
        "versione": root.get("version", ""),
        "titolo": first("Title"),
        "descrizione": first("Abstract")[:600],
        "costi": first("Fees")[:300],
        "condizioni": first("AccessConstraints")[:600],
        "strati": layers,
        "limiti": limits,
    }
    say(f"  il servizio si presenta così: {json.dumps(facts, ensure_ascii=False)[:1800]}")
    return facts


# The ways a box is asked for: the standard says latitude first for this system, servers differ.
WAYS = [
    ("2.0.0, latitudine prima", lambda w, s, e, n: {"service": "WFS", "version": "2.0.0", "request": "GetFeature", "typeNames": LAYER, "srsName": CRS, "bbox": f"{s:.7f},{w:.7f},{n:.7f},{e:.7f},{CRS}"}),
    ("2.0.0, longitudine prima", lambda w, s, e, n: {"service": "WFS", "version": "2.0.0", "request": "GetFeature", "typeNames": LAYER, "srsName": CRS, "bbox": f"{w:.7f},{s:.7f},{e:.7f},{n:.7f},{CRS}"}),
    ("2.0.0, senza sistema nel riquadro", lambda w, s, e, n: {"service": "WFS", "version": "2.0.0", "request": "GetFeature", "typeNames": LAYER, "bbox": f"{s:.7f},{w:.7f},{n:.7f},{e:.7f}"}),
    ("1.1.0, latitudine prima", lambda w, s, e, n: {"service": "WFS", "version": "1.1.0", "request": "GetFeature", "typeName": LAYER, "srsName": "EPSG:6706", "bbox": f"{s:.7f},{w:.7f},{n:.7f},{e:.7f}"}),
]


def rings_of(parcel: ET.Element) -> list[list[list[float]]]:
    """The rings of a parcel as [latitude, longitude] pairs: each outer ring first, then its holes."""
    rings = []
    for part in parcel.iter():
        if local(part.tag) not in ("exterior", "interior", "outerBoundaryIs", "innerBoundaryIs"):
            continue
        numbers = [float(value) for text in texts(part, "posList") + texts(part, "coordinates") for value in text.replace(",", " ").split()]
        pairs = [[numbers[index], numbers[index + 1]] for index in range(0, len(numbers) - 1, 2)]
        # Latitude first, whatever the answer does: Rimini is north of the 40th parallel and
        # east of no meridian past the 20th.
        if pairs and pairs[0][0] < pairs[0][1]:
            pairs = [[b, a] for a, b in pairs]
        if len(pairs) >= 4:
            hole = local(part.tag) in ("interior", "innerBoundaryIs")
            rings.append({"buco": hole, "punti": [[round(lat, 7), round(lon, 7)] for lat, lon in pairs]})
    return rings


def parcels_in(raw: bytes) -> list[dict]:
    root = ET.fromstring(raw)
    if local(root.tag) in ("ExceptionReport", "ServiceExceptionReport"):
        raise ValueError(f"il servizio rifiuta: {' '.join(texts(root, 'ExceptionText') + texts(root, 'ServiceException'))[:300]}")
    found = []
    for parcel in root.iter():
        if local(parcel.tag) != "CadastralParcel":
            continue
        rings = rings_of(parcel)
        if not rings:
            continue
        found.append(
            {
                "id": next(iter(texts(parcel, "localId")), parcel.get("{http://www.opengis.net/gml/3.2}id", "")),
                "etichetta": next(iter(texts(parcel, "label")), ""),
                "riferimento": next(iter(texts(parcel, "nationalCadastralReference")), ""),
                "anelli": rings,
            }
        )
    return found


def touches(parcel: dict, west: float, south: float, east: float, north: float) -> bool:
    points = [point for ring in parcel["anelli"] for point in ring["punti"]]
    lats, lons = [point[0] for point in points], [point[1] for point in points]
    return max(lats) >= south and min(lats) <= north and max(lons) >= west and min(lons) <= east


def taken(name: str, box: dict, facts: dict, way: list) -> bool:
    """Saves the parcels of one box. Says whether they came."""
    west, south, east, north = (float(box[key]) for key in ("ovest", "sud", "est", "nord"))
    metres_east = 111_320.0 * math.cos(math.radians((south + north) / 2))
    wide, tall = (east - west) * metres_east, (north - south) * 110_950.0
    if not (0 < wide <= WIDEST and 0 < tall <= WIDEST):
        say(f"    {name}: {wide:.0f} x {tall:.0f} m sono troppi per un riquadro (al più {WIDEST:.0f} m per lato)")
        return False
    columns, rows = math.ceil(wide / CELL), math.ceil(tall / CELL)
    parcels: dict[str, dict] = {}
    cells = [
        (
            (west + (east - west) * column / columns, south + (north - south) * row / rows, west + (east - west) * (column + 1) / columns, south + (north - south) * (row + 1) / rows),
            0,
        )
        for row in range(rows)
        for column in range(columns)
    ]
    asked_for = 0
    holes: list[tuple] = []
    while cells:
        cell, depth = cells.pop(0)
        asked_for += 1
        if asked_for > MOST_REQUESTS:
            say(f"    {name}: più di {MOST_REQUESTS} richieste per un riquadro sono troppe: mi fermo")
            return False
        came, refused = None, False
        # The way that worked once is the way of this service: the others are tried only
        # until one works.
        for label, asked in way if len(way) == 1 else WAYS:
            time.sleep(PAUSE)
            try:
                here = [parcel for parcel in parcels_in(fetch(asked(*cell))) if touches(parcel, *cell)]
            except (urllib.error.URLError, TimeoutError, ValueError, ET.ParseError, OSError) as error:
                say(f"    cella di {(cell[2] - cell[0]) * metres_east:.0f} m ({label}): {str(error)[:300]}")
                if isinstance(error, urllib.error.HTTPError) and error.code in (403, 429, 503):
                    say("    il servizio chiude la porta: non insisto")
                    return False
                refused = isinstance(error, ValueError)
                continue
            if here or len(way) == 1:
                came = here
                if len(way) != 1:
                    say(f"    il servizio risponde a: {label}")
                    way[:] = [(label, asked)]
                break
        if came is None and refused and depth < DEEPEST:
            # A cell with too much in it for one answer: asked again in four quarters, once. The
            # very first cell of a box too, before anyone knows which way the service answers.
            w, s, e, n = cell
            mx, my = (w + e) / 2, (s + n) / 2
            cells += [((w, s, mx, my), depth + 1), ((mx, s, e, my), depth + 1), ((w, my, mx, n), depth + 1), ((mx, my, e, n), depth + 1)]
            continue
        if came is None and refused and depth == DEEPEST:
            holes.append(cell)
            continue
        if came is None:
            say(f"    {name}: una cella senza risposta buona")
            return False
        if len(came) >= MANY:
            say(f"    {name}: {len(came)} particelle in una cella sono troppe, la risposta può essere tronca")
            return False
        for parcel in came:
            parcels.setdefault(parcel["id"] or json.dumps(parcel["anelli"][0]["punti"][0]), parcel)
    if not parcels:
        say(f"    {name}: nessuna particella nel riquadro")
        return False
    lost = sum((e - w) * (n - s) for w, s, e, n in holes) / ((east - west) * (north - south))
    if holes:
        say(f"    {name}: {len(holes)} celle rifiutate anche da piccole, {lost:.0%} del riquadro")
    if lost > MOST_MISSING:
        say(f"    {name}: manca troppo, non salvo")
        return False
    OUT.mkdir(parents=True, exist_ok=True)
    body = {
        "fonte": SOURCE,
        "servizio": WFS,
        "strato": LAYER,
        "licenza": LICENCE,
        "dichiarato_dal_servizio": {key: facts.get(key, "") for key in ("titolo", "costi", "condizioni")},
        "che cosa": box.get("che cosa", ""),
        "scaricato": datetime.datetime.now(datetime.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
        "sistema": "ETRF2000 (EPSG:6706): [latitudine, longitudine]",
        "ovest": west,
        "sud": south,
        "est": east,
        "nord": north,
        **({"celle_rifiutate": [[round(side, 7) for side in cell] for cell in holes]} if holes else {}),
        "particelle": sorted(parcels.values(), key=lambda parcel: parcel["id"]),
    }
    with gzip.GzipFile(OUT / f"{name}.json.gz", "wb", mtime=0) as packed:
        packed.write(json.dumps(body, ensure_ascii=False, separators=(",", ":")).encode("utf-8"))
    say(f"    {name}: {len(parcels)} particelle in {asked_for} richieste")
    return True


def main() -> None:
    boxes = json.loads(LIST.read_text(encoding="utf-8"))
    say(f"Particelle dalla cartografia catastale dell'Agenzia delle Entrate, {datetime.date.today().isoformat()}")
    say(f"  servizio: {WFS} (strato {LAYER}); licenza: {LICENCE}")
    waiting = {name: box for name, box in boxes.items() if not name.startswith("_") and ("--di-nuovo" in sys.argv or not (OUT / f"{name}.json.gz").exists())}
    missing = []
    if waiting:
        try:
            facts = described()
        except (urllib.error.URLError, TimeoutError, ET.ParseError, OSError) as error:
            say(f"  il servizio non si presenta ({str(error)[:300]}): non insisto")
            facts, missing = {}, list(waiting)
            waiting = {}
        way: list = []
        for name, box in waiting.items():
            say(f"  {name}:")
            if not taken(name, box, facts, way):
                missing.append(name)
    else:
        say("  tutti i riquadri sono già nella repo (per rifarli: --di-nuovo)")
    REPORT.write_text("\n".join(LINES) + "\n", encoding="utf-8")
    if missing:
        sys.exit(f"non sono arrivati: {', '.join(missing)}")


if __name__ == "__main__":
    main()
