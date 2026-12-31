#!/usr/bin/env python3
"""Acque, sponde, ponti, verde, muri e strade dal Database Topografico Regionale dell'Emilia-Romagna.

Il DBTR è la carta tecnica della Regione fatta di oggetti: l'alveo, il ponte, la siepe, l'albero
isolato, il muro di sostegno, il marciapiede, ognuno col suo contorno (scala 1:5.000, dati aperti
CC BY 4.0). La Regione lo pubblica come servizio WMS, che oltre alle immagini sa disegnare **in
linee** (SVG): una richiesta per strato dà i contorni veri, coi decimali, e qui si riportano in
latitudine e longitudine. Niente immagini da ricalcare.

Uso (da un computer collegato, o dal flusso «DBTR Regione»); un gruppo già nella repo non si riscarica,
se non con `--di-nuovo`:

    python3 scripts/dbtr_regione.py acque     # acque, sponde, argini, opere portuali, ponti
    python3 scripts/dbtr_regione.py verde     # alberi isolati, filari, siepi, aree verdi
    python3 scripts/dbtr_regione.py suolo     # carreggiate, marciapiedi, ciclabili, muri, scarpate
    python3 scripts/dbtr_regione.py volumi    # edifici, unità volumetriche, falde

Ogni gruppo è un file, `data/regione/dbtr-<gruppo>.json.gz`, con dentro la fonte, la licenza, la data
e, strato per strato, i contorni. Poche richieste (una per strato, quattro per i pochi strati che il
servizio mostra solo da vicino), con una pausa: se il servizio chiude la porta lo script esce con
errore e di quel gruppo non salva niente.

Che cosa NON c'è: gli attributi degli oggetti (il disegno porta solo la forma). Si chiedono quelli
dei ponti, uno per uno perché sono pochi, e per gli altri strati uno o due esempi per ogni tinta del
disegno (`legenda`: che cosa vuol dire quel colore). Alcuni sono sbagliati all'origine (il ponte di
Tiberio vi risulta «su travi, calcestruzzo»): valgono i contorni, non le etichette.

I tratteggi con cui il servizio riempie certe aree non sono oggetti: si riconoscono (tanti tratti
dritti, tutti paralleli) e si scartano; dell'alveo, che è disegnato solo a tratteggio, resta il
contorno a cui i tratti sono tagliati.
"""

from __future__ import annotations

import datetime
import gzip
import json
import math
import re
import sys
import time
import urllib.error
import urllib.parse
import xml.etree.ElementTree as ET

import istantanea_regione as regione

# A generic name: a service has no need to know whose map this is.
regione.USER_AGENT = "open-data-map-client/0.1"
WMS = "https://servizigis.regione.emilia-romagna.it/wms/dbtr"
LICENCE = "CC BY 4.0: Regione Emilia-Romagna, Database Topografico Regionale (va citata la fonte)"
# The widest drawing the service makes, in points.
WIDEST = 4096
# Seconds between two requests, on top of those of `regione.fetch`: with less, after some thirty of them
# the service refused the connection.
PAUSE = 2.5
# What each group takes: the layer, what it is, and whether the service shows it only from near.
GROUPS: dict[str, dict[str, tuple[str, bool]]] = {
    "acque": {
        "AAI_Alveo": ("alveo dei corsi d'acqua", False),
        "ABA_Area_bagnata": ("dove c'è acqua", False),
        "SDA_Specchio_di_acqua": ("laghi, vasche", False),
        "MAR_Area_di_mare": ("mare", False),
        "CAN_Canale": ("canali, la linea di mezzo", False),
        "FIU_Corso_di_acqua_naturale": ("fiumi e fossi, la linea di mezzo", False),
        "COS_Linea_di_costa_marina": ("linea di costa", False),
        "OPT_Opera_portuale_o_di_difesa_costa": ("banchine, moli, scogliere", False),
        "OIR_Opera_idraulica_di_regolazione": ("chiuse, briglie, sfioratori", False),
        "ARG_Argine": ("argini", False),
        "ITS_POR_Area_a_servizio_portuale": ("aree del porto", False),
        "PON_Ponte_viadotto_cavalcavia": ("ponti, viadotti, cavalcavia", False),
        "GAL_Galleria": ("gallerie e sottopassi", False),
    },
    "verde": {
        "ALB_Albero_isolato": ("alberi isolati (chioma di almeno 5 m)", True),
        "FIL_Filare_di_alberi": ("filari", False),
        "SIE_Siepe": ("siepi", False),
        "PSR_Area_verde": ("parchi, giardini, aiuole", False),
        "BSC_Bosco": ("boschi", False),
        "VPR_Formazione_particolare": ("vegetazione dei fiumi e delle rive", False),
        "PAI_Pascolo_o_incolto": ("prati e incolti", False),
    },
    "suolo": {
        "ACS_Area_di_circolazione_veicolare": ("carreggiate", False),
        "ACP_Area_di_circolazione_pedonale": ("marciapiedi e aree pedonali", False),
        "ACI_Area_di_circolazione_ciclabile": ("piste ciclabili", False),
        "AVS_Area_di_viabilita_mista_secondaria": ("viali e passaggi", False),
        "MSD_Muro_di_sostegno_e_ritenuta_del_terreno": ("muri di sostegno", False),
        "MDV_Muro_o_divisione_in_spessore": ("muri", False),
        "DIV_Elemento_divisorio_lineare": ("muretti, recinzioni", False),
        "MAL_Manufatto_lineare": ("manufatti lineari", False),
        "SCA_Scarpata": ("scarpate", False),
        "OSC_Orlo_di_Scarpata": ("orli di scarpata", False),
        "MED_Manufatto_monumentale_e_di_arredo_urbano": ("monumenti, fontane, scale", False),
        "MTR_Manufatto_del_trasporto": ("banchine, pensiline", False),
    },
    "volumi": {
        "EDI_Edificio": ("edifici", False),
        "UVL_Unita_volumetrica": ("pezzi di edificio, ognuno di un'altezza sola", True),
        "FDA_Falda": ("falde dei tetti", False),
        "MIN_Manufatto_industriale": ("manufatti industriali", False),
    },
}
NUMBER = re.compile(r"[-+]?(?:\d+\.?\d*|\.\d+)(?:[eE][-+]?\d+)?")
Matrix = tuple[float, float, float, float, float, float]
STILL: Matrix = (1.0, 0.0, 0.0, 1.0, 0.0, 0.0)


def times(a: Matrix, b: Matrix) -> Matrix:
    return (
        a[0] * b[0] + a[2] * b[1],
        a[1] * b[0] + a[3] * b[1],
        a[0] * b[2] + a[2] * b[3],
        a[1] * b[2] + a[3] * b[3],
        a[0] * b[4] + a[2] * b[5] + a[4],
        a[1] * b[4] + a[3] * b[5] + a[5],
    )


def moved(matrix: Matrix, words: str | None) -> Matrix:
    """The matrix after the `transform` of an element."""
    for kind, inside in re.findall(r"(\w+)\s*\(([^)]*)\)", words or ""):
        numbers = [float(one) for one in NUMBER.findall(inside)]
        if kind == "matrix" and len(numbers) == 6:
            step = tuple(numbers)
        elif kind == "translate":
            step = (1.0, 0.0, 0.0, 1.0, numbers[0], numbers[1] if len(numbers) > 1 else 0.0)
        elif kind == "scale":
            step = (numbers[0], 0.0, 0.0, numbers[-1], 0.0, 0.0)
        elif kind == "rotate":
            turn = math.radians(numbers[0])
            step = (math.cos(turn), math.sin(turn), -math.sin(turn), math.cos(turn), 0.0, 0.0)
            if len(numbers) == 3:
                step = times(times((1.0, 0.0, 0.0, 1.0, numbers[1], numbers[2]), step), (1.0, 0.0, 0.0, 1.0, -numbers[1], -numbers[2]))
        else:
            continue
        matrix = times(matrix, step)
    return matrix


def strokes(words: str) -> list[tuple[list[tuple[float, float]], bool]]:
    """The lines of a path: their points, and whether each is closed. A curve counts by its ends."""
    lines: list[tuple[list[tuple[float, float]], bool]] = []
    points: list[tuple[float, float]] = []
    for letter, inside in re.findall(r"([MLCZHV])([^MLCZHV]*)", words):
        numbers = [float(one) for one in NUMBER.findall(inside)]
        if letter == "M":
            if len(points) > 1:
                lines.append((points, False))
            points = [(numbers[0], numbers[1])] if len(numbers) > 1 else []
            numbers = numbers[2:]
            letter = "L"
        if letter == "L":
            points += list(zip(numbers[::2], numbers[1::2]))
        elif letter == "C":
            points += list(zip(numbers[4::6], numbers[5::6]))
        elif letter == "H" and points:
            points += [(number, points[-1][1]) for number in numbers]
        elif letter == "V" and points:
            points += [(points[-1][0], number) for number in numbers]
        elif letter == "Z":
            if len(points) > 2:
                lines.append((points, True))
            points = []
    if len(points) > 1:
        lines.append((points, False))
    return lines


def read(raw: bytes, box: regione.Box) -> list[dict]:
    """What a drawing holds, in latitude and longitude: shapes (their lines) and marks (one point)."""
    # A character the font of a symbol uses may not be allowed in XML: it says nothing anyway.
    text = re.sub(r"&#(?:x[0-9a-fA-F]+|\d+);", "?", raw.decode("utf-8", "replace"))
    text = re.sub(r"[\x00-\x08\x0b\x0c\x0e-\x1f]", "?", text)
    root = ET.fromstring(re.sub(r"<!DOCTYPE[^>]*>", "", text))
    _, _, wide, high = (float(one) for one in root.attrib["viewBox"].split())
    south, west, north, east = box
    found: list[dict] = []

    def place(matrix: Matrix, x: float, y: float) -> list[float]:
        across, down = matrix[0] * x + matrix[2] * y + matrix[4], matrix[1] * x + matrix[3] * y + matrix[5]
        return [round(north - down / high * (north - south), 7), round(west + across / wide * (east - west), 7)]

    def walk(element: ET.Element, matrix: Matrix) -> None:
        matrix = moved(matrix, element.attrib.get("transform"))
        kind = element.tag.rsplit("}", 1)[-1]
        if kind == "clipPath":
            # An area filled with strokes has its outline here: the strokes are cut to it.
            for path in element:
                lines = [{"punti": [place(moved(matrix, path.attrib.get("transform")), *point) for point in points], "chiusa": closed} for points, closed in strokes(path.attrib.get("d", ""))]
                if lines:
                    found.append({"linee": lines, "tinta": {"riempita": "a tratteggio"}})
            return
        if kind in ("style", "pattern"):
            return
        look = {key: element.attrib[key] for key in ("stroke", "fill") if element.attrib.get(key, "none") != "none"}
        if kind == "path":
            lines = [{"punti": [place(matrix, *point) for point in points], "chiusa": closed} for points, closed in strokes(element.attrib.get("d", ""))]
            if lines:
                found.append({"linee": lines, "tinta": look})
        elif kind == "text":
            found.append({"punto": place(matrix, float((element.attrib.get("x") or "0").split()[0]), float((element.attrib.get("y") or "0").split()[0])), "tinta": look})
        elif kind in ("polygon", "polyline"):
            numbers = [float(one) for one in NUMBER.findall(element.attrib.get("points", ""))]
            found.append({"linee": [{"punti": [place(matrix, *point) for point in zip(numbers[::2], numbers[1::2])], "chiusa": kind == "polygon"}], "tinta": look})
        elif kind == "circle":
            found.append({"punto": place(matrix, float(element.attrib["cx"]), float(element.attrib["cy"])), "tinta": look})
        elif kind == "image":
            regione.say("    attenzione: un pezzo è un'immagine, non linee")
        for child in element:
            walk(child, matrix)

    walk(root, STILL)
    return found


def drawn(layer: str, box: regione.Box) -> list[dict]:
    """One layer over one box."""
    time.sleep(PAUSE)
    south, west, north, east = box
    # Square points in degrees, as the services draw them.
    wide = WIDEST
    high = math.ceil((north - south) / (east - west) * wide)
    if high > WIDEST:
        wide, high = math.floor(WIDEST * wide / high), WIDEST
    north = south + high * (east - west) / wide
    params = {
        "service": "WMS",
        "version": "1.3.0",
        "request": "GetMap",
        "layers": layer,
        "styles": "",
        "crs": "EPSG:4326",
        "bbox": f"{south:.9f},{west:.9f},{north:.9f},{east:.9f}",
        "width": wide,
        "height": high,
        "format": "image/svg+xml",
        "transparent": "TRUE",
    }
    raw = regione.fetch(f"{WMS}?{urllib.parse.urlencode(params)}", timeout=180)
    if b"<svg" not in raw[:2000]:
        raise ValueError(f"la risposta non è un disegno: {raw[:300]!r}")
    TAKEN.append(len(raw))
    return read(raw, (south, west, north, east))


TAKEN: list[int] = []
SILENT: list[str] = []


def pieces(box: regione.Box, near: bool) -> list[regione.Box]:
    """The boxes to ask: the whole area, or its four quarters for what is shown only from near."""
    if not near:
        return [box]
    south, west, north, east = box
    lat, lon = (south + north) / 2, (west + east) / 2
    return [(south, west, lat, lon), (south, lon, lat, east), (lat, west, north, lon), (lat, lon, north, east)]


def inside(one: dict, box: regione.Box) -> bool:
    """Whether a thing belongs to a quarter: the service draws whole also what only touches it."""
    points = [one["punto"]] if "punto" in one else [point for line in one["linee"] for point in line["punti"]]
    lat, lon = sum(point[0] for point in points) / len(points), sum(point[1] for point in points) / len(points)
    return box[0] <= lat < box[2] and box[1] <= lon < box[3]


def without_hatching(found: list[dict]) -> tuple[list[dict], int]:
    """The things without the strokes that only fill an area: many of one look, two points each, all parallel."""
    looks: dict[str, list[dict]] = {}
    for one in found:
        looks.setdefault(json.dumps(one["tinta"], sort_keys=True), []).append(one)
    kept, dropped = [], 0
    for things in looks.values():
        turns = []
        for one in things:
            lines = one.get("linee", [])
            if len(lines) == 1 and not lines[0]["chiusa"] and len(lines[0]["punti"]) == 2:
                (lat1, lon1), (lat2, lon2) = lines[0]["punti"]
                turns.append(math.degrees(math.atan2((lat2 - lat1) / 0.72, lon2 - lon1)) % 180.0)
        common = sorted(turns)[len(turns) // 2] if turns else 0.0
        near = sum(1 for turn in turns if min(abs(turn - common), 180.0 - abs(turn - common)) < 3.0)
        if len(things) >= 12 and near > 0.9 * len(things):
            dropped += len(things)
        else:
            kept += things
    return kept, dropped


def without_edges(found: list[dict]) -> list[dict]:
    """The things without the bare edges of areas already there with their filling (areas cut by the border)."""
    edges = {one["tinta"]["stroke"] for one in found if {"stroke", "fill"} <= set(one["tinta"])}
    return [one for one in found if "fill" in one["tinta"] or one["tinta"].get("stroke") not in edges]


def framed(one: dict, box: regione.Box) -> bool:
    """Whether a shape is only the rectangle of the drawing itself."""
    points = [point for line in one["linee"] for point in line["punti"]]
    lats, lons = [point[0] for point in points], [point[1] for point in points]
    return len(points) <= 5 and max(lats) - min(lats) > 0.98 * (box[2] - box[0]) and max(lons) - min(lons) > 0.98 * (box[3] - box[1])


def key_of(one: dict) -> str:
    """The same thing drawn twice (its filling and its edge, or in two quarters) has the same key."""
    if "punto" in one:
        return "p" + ",".join(f"{value:.6f}" for value in one["punto"])
    return "l" + ";".join(",".join(f"{value:.6f}" for value in point) for line in one["linee"] for point in sorted(line["punti"]))


def told(layer: str, lat: float, lon: float) -> dict | None:
    """What the service says of the thing at a place: its attributes, and its own coordinates."""
    time.sleep(PAUSE)
    half = 0.0003
    params = {
        "service": "WMS",
        "version": "1.3.0",
        "request": "GetFeatureInfo",
        "layers": layer,
        "query_layers": layer,
        "styles": "",
        "crs": "EPSG:4326",
        "bbox": f"{lat - half},{lon - half},{lat + half},{lon + half}",
        "width": 301,
        "height": 301,
        "i": 150,
        "j": 150,
        "info_format": "application/vnd.esri.wms_raw_xml",
        "feature_count": 3,
        "format": "image/png",
    }
    # An answer that does not come takes nothing away from the shapes; after two of them, no more is asked.
    if len(SILENT) >= 2:
        return None
    try:
        root = ET.fromstring(regione.fetch(f"{WMS}?{urllib.parse.urlencode(params)}", timeout=60))
    except (urllib.error.URLError, TimeoutError, ET.ParseError, OSError) as error:
        SILENT.append(str(error))
        regione.say(f"    una domanda senza risposta ({error})")
        return None
    local = lambda one: one.tag.rsplit("}", 1)[-1]  # noqa: E731
    for thing in root.iter():
        if local(thing) != "FeatureInfo":
            continue
        fields = {}
        for field in thing.iter():
            if local(field) == "Field":
                parts = {local(part): " ".join((part.text or "").split()) for part in field}
                fields[parts.get("FieldName", "?")] = parts.get("FieldValue", "")
        rings = [[one for one in ring.iter() if local(one) == "Point"] for ring in thing.iter() if local(ring) == "Ring"]
        places = lambda points: [[float(value) for value in (one.text or "").split(",")[:2]][::-1] for one in points]  # noqa: E731
        return {"attributi": fields, "punti": places(one for one in thing.iter() if local(one) == "Point"), "anelli": [places(ring) for ring in rings]}
    return None


# What is worth keeping of the attributes of a bridge.
BRIDGE = {"D_ty_pon": "tipo", "D_ty_stt": "struttura", "D_ty_mat": "materiale", "D_n_vie": "vie", "Data_agg": "aggiornato", "Tipo_fonte": "fonte", "SHAPE.AREA": "area_m2"}


# Where the mark of a tree starts from its tree, in points of the drawing (down and to the left): a mark is a
# letter of a font. Measured on one tree at two scales; checked at every run on another.
MARK = (4.65, 4.70)


def meaning(layer: str, found: list[dict]) -> dict[str, list[str]]:
    """What each look of a layer stands for, asked of two things of that look."""
    looks: dict[str, list[dict]] = {}
    for one in found:
        looks.setdefault(json.dumps(one["tinta"], sort_keys=True), []).append(one)
    told_so: dict[str, list[str]] = {}
    for look, things in list(looks.items())[:12]:
        for one in {0: things[0], 1: things[len(things) // 2]}.values():
            points = [one["punto"]] if "punto" in one else one["linee"][0]["punti"]
            # On its line, half way between two corners: surely on it, whatever its shape.
            lat, lon = ((points[0][0] + points[1][0]) / 2, (points[0][1] + points[1][1]) / 2) if len(points) > 1 else points[0]
            facts = told(layer, lat, lon)
            words = [value for key, value in ((facts or {}).get("attributi") or {}).items() if re.match(r"d_(?!tipo_agg|metodo)|tipo (?!agg)", key, re.IGNORECASE) and value not in ("", "Null", "Non assegnato")]
            says = ", ".join(words)[:200]
            if says and says not in told_so.setdefault(look, []):
                told_so[look].append(says)
    return told_so


def middle(lines: list[dict]) -> tuple[float, float]:
    points = lines[0]["punti"]
    return sum(one[0] for one in points) / len(points), sum(one[1] for one in points) / len(points)


def without_legend(layer: str, known: dict) -> bool:
    """Whether nobody has asked yet what the looks of a layer stand for (where there is something to ask)."""
    return bool(known.get("oggetti")) and "legenda" not in known and layer[:4] not in ("PON_", "ALB_", "AAI_", "UVL_")


def completed(name: str) -> None:
    """Asks only what is missing in a group already here: the meaning of the looks, a layer that came empty."""
    path = regione.OUT / f"dbtr-{name}.json.gz"
    with gzip.open(path, "rt", encoding="utf-8") as packed:
        body = json.load(packed)
    before = json.dumps(body, sort_keys=True)
    for layer, known in body["strati"].items():
        if known.pop("da rifare", False):
            again = taken(layer, *GROUPS[name][layer], regione.area())
            if again is None:
                known["da rifare"] = True
            else:
                known["oggetti"] = again
        if without_legend(layer, known) and not SILENT:
            legend = meaning(layer, known["oggetti"])
            if not SILENT:
                known["legenda"] = legend
            for look, says in legend.items():
                regione.say(f"    {layer} {look}: {' / '.join(says)}")
    if json.dumps(body, sort_keys=True) != before:
        regione.save(path.name, body)


def taken(layer: str, what: str, near: bool, box: regione.Box) -> list[dict] | None:
    """The things of one layer over the area, clean; nothing if the service did not give them all."""
    things: dict[str, dict] = {}
    try:
        for piece in pieces(box, near):
            for one in drawn(layer, piece):
                if layer.startswith("ALB_") and "punto" in one:
                    step = (piece[3] - piece[1]) / WIDEST
                    one["punto"] = [round(one["punto"][0] + MARK[0] * step, 7), round(one["punto"][1] + MARK[1] * step, 7)]
                if near and not inside(one, piece):
                    continue
                kept = things.setdefault(key_of(one), one)
                kept["tinta"] = {**one["tinta"], **kept["tinta"]}
    except (urllib.error.URLError, TimeoutError, ValueError, ET.ParseError, OSError) as error:
        regione.say(f"  {layer}: non arrivato ({error})")
        return None
    found, hatching = without_hatching(list(things.values()))
    # The frame of the whole drawing is an outline too, of nothing.
    found = [one for one in without_edges(found) if "punto" in one or not framed(one, box)]
    if layer.startswith("GAL_"):
        # A tunnel is filled with a shade, slice by slice: only its outline is a thing.
        found = [one for one in found if "stroke" in one["tinta"]]
    marks = sum(1 for one in found if "punto" in one)
    regione.say(f"  {layer} ({what}): {len(found)} oggetti ({marks} punti, {sum(len(one.get('linee', [])) for one in found)} linee; {hatching} tratteggi scartati)")
    return found


def group(name: str) -> bool:
    """Takes one group of layers; says whether it all came."""
    box = regione.area()
    layers, seen_whole = {}, True
    for layer, (what, near) in GROUPS[name].items():
        found = taken(layer, what, near, box)
        if found is None:
            seen_whole = False
            break
        marks = [one for one in found if "punto" in one]
        if marks and layer.startswith("ALB_") and not SILENT:
            sure = sum(1 for mark in marks[:: max(1, len(marks) // 5)][:5] if told(layer, *mark["punto"]))
            regione.say(f"    il posto degli alberi è giusto: il servizio ne trova {sure} su 5 dove diciamo noi")
            if sure < 3:
                raise SystemExit("il segno degli alberi non sta più dove stava: va rimisurato (MARK)")
        if layer.startswith("PON_"):
            for one in found:
                facts = told(layer, *middle(one["linee"]))
                if facts:
                    one["detto"] = {kept: facts["attributi"][key] for key, kept in BRIDGE.items() if facts["attributi"].get(key)}
        layers[layer] = {"che cosa": what, "oggetti": found}
    if not seen_whole or regione.GONE:
        regione.say(f"  {name}: non salvato, non è arrivato tutto")
        return False
    regione.save(
        f"dbtr-{name}.json.gz",
        {
            "fonte": "Regione Emilia-Romagna, Database Topografico Regionale (DBTR, «release corrente»)",
            "servizio": WMS,
            "licenza": LICENCE,
            "scaricato": datetime.datetime.now(datetime.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
            "coordinate": "[latitudine, longitudine], WGS84",
            "strati": layers,
        },
    )
    regione.say(f"  {name}: {len(TAKEN)} disegni, {sum(TAKEN)} byte")
    return True


def written(name: str, *, again: bool) -> None:
    """Keeps the report beside the data; a round that only fills gaps adds to it."""
    path = regione.OUT / f"dbtr-{name}.txt"
    before = path.read_text(encoding="utf-8") + "\n" if again and path.exists() else ""
    if not again or len(regione.report) > 2:
        path.write_text(before + "\n".join(regione.report) + "\n", encoding="utf-8")


def main() -> None:
    wanted = [one for one in sys.argv[1:] if one in GROUPS]
    if len(wanted) != 1:
        raise SystemExit(f"quale gruppo? uno solo fra: {', '.join(GROUPS)}")
    regione.say(f"Database Topografico Regionale, gruppo «{wanted[0]}», {datetime.date.today().isoformat()}")
    if (regione.OUT / f"dbtr-{wanted[0]}.json.gz").exists() and "--di-nuovo" not in sys.argv:
        # The shapes are here: only what is still missing is asked, and slowly.
        regione.say("  già nella repo (per rifarlo: --di-nuovo); chiedo solo ciò che manca")
        completed(wanted[0])
        written(wanted[0], again=True)
        return
    if not group(wanted[0]):
        raise SystemExit("non è arrivato tutto: niente di salvato")
    completed(wanted[0])
    written(wanted[0], again=False)


if __name__ == "__main__":
    main()
