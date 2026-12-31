#!/usr/bin/env python3
"""Edifici, monumenti e parchi dai dati aperti del Comune di Rimini (ufficio SIT).

Il Comune pubblica i suoi strati cartografici come dati aperti, licenza Creative Commons Attribuzione
(lo dice la scheda di ognuno su https://dati.comune.rimini.it: vedi `docs/FONTI.md`), e li serve da una
piattaforma di mappe che si può interrogare per area. Qui si chiede solo ciò che sta dentro la mappa, non
tutto il comune: per ogni insieme la sua carta d'identità (che cosa dichiara di sé, con quale licenza,
quali campi ha), poi gli oggetti dell'area, a pagine.

Uso (da un computer collegato, o dal flusso «Comune Rimini»), un insieme alla volta:

    python3 scripts/comune_rimini.py edifici|monumenti|parchi [--di-nuovo]

Salva `data/comune/<insieme>.json.gz` (fonte, scheda, licenza, data, campi, oggetti con le coordinate in
[latitudine, longitudine]) e `<insieme>.txt`, il rapporto. Un insieme che non dichiara la licenza, o che
arriva a metà, non si salva. I campi che dicono chi ha scritto una riga (nomi, indirizzi di posta) si
lasciano fuori: alla mappa non servono.
"""

from __future__ import annotations

import datetime
import gzip
import json
import pathlib
import re
import sys
import time
import urllib.error
import urllib.parse
import urllib.request

import istantanea_regione as regione

ROOT = pathlib.Path(__file__).resolve().parent.parent
OUT = ROOT / "data" / "comune"
CATALOGUE = "https://dati.comune.rimini.it/dataset"
ITEMS = "https://www.arcgis.com/sharing/rest/content/items"
# A generic name: a service has no need to know whose map this is.
USER_AGENT = "open-data-map-client/0.1"
LICENCE = "Creative Commons Attribuzione (CC BY): Comune di Rimini, dati aperti cartografici (va citata la fonte)"
# Each set: its sheet in the catalogue (where the licence was read), its number on the platform, its layer.
SETS = {
    "edifici": ("edifici1", "1a17cadb47a641738617b52bd1e32305", 2, "gli edifici del SIT, su base catastale"),
    "monumenti": ("monumenti-e-chiese", "e5f8e25d3d904f349b0d68edc7d968e9", 4, "monumenti e chiese, coi nomi"),
    "parchi": ("parchi1", "167823d2b1de4016a9288418f24abc02", 0, "i parchi che hanno un nome"),
}
# The set of the buildings is drawn on the cadastre, but published a couple of metres away from it, all by the
# same amount (`scripts/controllo_fonti.py` measures it against `data/catasto/`): metres east and north to
# add to put it back. The coordinates are saved as they come; this is written beside them.
APART = {"edifici": (-0.91, -1.79)}
# Only these may answer: the platform the Municipality uses, and its own servers.
HOSTS = re.compile(r"(^|\.)(arcgis\.com|comune\.rimini\.it)$")
# Who wrote a row is nobody's business here.
PEOPLE = re.compile(r"user|editor|creator|utente|e?mail|telef|phone|autore|compilat", re.IGNORECASE)
PAUSE, PAGE, MOST_PAGES = 1.5, 1000, 12
LINES: list[str] = []


def say(text: str) -> None:
    print(text, flush=True)
    LINES.append(text)


def asked(address: str, **params: object) -> dict:
    """One polite question; an answer that is an error is an error here too."""
    host = urllib.parse.urlparse(address).hostname or ""
    if not address.startswith("https://") or not HOSTS.search(host):
        raise ValueError(f"indirizzo fuori da quelli attesi: {host}")
    time.sleep(PAUSE)
    request = urllib.request.Request(f"{address}?{urllib.parse.urlencode(params)}", headers={"User-Agent": USER_AGENT})
    with urllib.request.urlopen(request, timeout=90) as answer:
        told = json.loads(answer.read())
    if "error" in told:
        raise ValueError(f"il servizio rifiuta: {str(told['error'])[:300]}")
    return told


def plain(text: object) -> str:
    return " ".join(re.sub(r"<[^>]+>", " ", str(text or "")).split())


def shape(geometry: dict | None) -> list[list[list[float]]]:
    """The lines (or the only point) of a GeoJSON geometry, as [latitude, longitude]."""
    kind, given = (geometry or {}).get("type"), (geometry or {}).get("coordinates")
    lines = {"Point": lambda: [[given]], "MultiPoint": lambda: [[one] for one in given], "LineString": lambda: [given], "MultiLineString": lambda: given, "Polygon": lambda: given, "MultiPolygon": lambda: [ring for part in given for ring in part]}
    if kind not in lines or not given:
        return []
    return [[[round(point[1], 7), round(point[0], 7)] for point in line] for line in lines[kind]()]


def taken(name: str) -> None:
    sheet, item, layer, what = SETS[name]
    identity = asked(f"{ITEMS}/{item}", f="json")
    says = {"titolo": plain(identity.get("title")), "descrizione": plain(identity.get("snippet") or identity.get("description"))[:400], "licenza": plain(identity.get("licenseInfo"))[:600], "crediti": plain(identity.get("accessInformation"))[:200], "accesso": identity.get("access")}
    changed = identity.get("modified")
    if changed:
        says["aggiornato"] = datetime.datetime.fromtimestamp(changed / 1000, datetime.timezone.utc).strftime("%Y-%m-%d")
    say(f"  si presenta così: {json.dumps(says, ensure_ascii=False)}")
    if identity.get("access") != "public":
        raise ValueError("l'insieme non è pubblico: non si prende")
    if re.search(r"non commerc|by-nc|by-nd|riservat|vietat|all rights reserved", says["licenza"], re.IGNORECASE):
        raise ValueError("sulla piattaforma dichiara una licenza diversa da quella della scheda: non si prende")
    service = str(identity.get("url") or "").rstrip("/")
    if not re.search(r"/\d+$", service):
        service = f"{service}/{layer}"
    facts = asked(service, f="json")
    fields = [one["name"] for one in facts.get("fields") or [] if not PEOPLE.search(one["name"])]
    told = {one["name"]: one.get("alias") or one["name"] for one in facts.get("fields") or [] if one["name"] in fields}
    # When the rows themselves were last changed, if the layer tells.
    edited = (facts.get("editingInfo") or {}).get("dataLastEditDate") or (facts.get("editingInfo") or {}).get("lastEditDate")
    if edited:
        says["righe aggiornate"] = datetime.datetime.fromtimestamp(edited / 1000, datetime.timezone.utc).strftime("%Y-%m-%d")
    say(f"  strato: {facts.get('name')} ({facts.get('geometryType')}), righe aggiornate {says.get('righe aggiornate', 'non lo dice')}; campi: {told}; crediti: {plain(facts.get('copyrightText'))[:200]}")
    south, west, north, east = regione.area()
    page = min(PAGE, int(facts.get("maxRecordCount") or PAGE))
    question = {"geometry": f"{west},{south},{east},{north}", "geometryType": "esriGeometryEnvelope", "inSR": 4326, "spatialRel": "esriSpatialRelIntersects", "where": "1=1"}
    count = asked(f"{service}/query", **question, returnCountOnly="true", f="json").get("count")
    say(f"  dentro la mappa: {count}")
    things: list[dict] = []
    for number in range(MOST_PAGES):
        answer = asked(f"{service}/query", **question, outFields=",".join(fields), outSR=4326, resultOffset=number * page, resultRecordCount=page, f="geojson")
        came = answer.get("features", [])
        for one in came:
            lines = shape(one.get("geometry"))
            kept = {key: (value.strip() if isinstance(value, str) else value) for key, value in (one.get("properties") or {}).items() if value not in (None, "", " ") and not PEOPLE.search(key)}
            things.append({"campi": kept, "linee": lines})
        if len(came) < page:
            break
    if count is not None and len(things) != count:
        raise ValueError(f"arrivati {len(things)} oggetti su {count}: non si salva")
    OUT.mkdir(parents=True, exist_ok=True)
    body = {
        "fonte": "Comune di Rimini, ufficio SIT, dati aperti cartografici",
        "scheda": f"{CATALOGUE}/{sheet}",
        "servizio": service,
        "che cosa": what,
        "licenza": LICENCE,
        "dichiarato": says,
        "scaricato": datetime.datetime.now(datetime.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
        "coordinate": "[latitudine, longitudine], WGS84",
        **({"da_spostare_m": {"est": APART[name][0], "nord": APART[name][1], "perché": "scarto mediano dagli spigoli delle particelle del catasto con lo stesso numero, nei quattro riquadri di data/catasto (fra un riquadro e l'altro cambia di 0,3 m)"}} if name in APART else {}),
        "geometria": facts.get("geometryType"),
        "campi": told,
        "oggetti": things,
    }
    target = OUT / f"{name}.json.gz"
    with gzip.GzipFile(target, "wb", mtime=0) as packed:
        packed.write(json.dumps(body, ensure_ascii=False, separators=(",", ":")).encode("utf-8"))
    say(f"  salvato {target.relative_to(ROOT)} ({target.stat().st_size} byte, {len(things)} oggetti)")
    (OUT / f"{name}.txt").write_text("\n".join(LINES) + "\n", encoding="utf-8")


def main() -> None:
    wanted = [one for one in sys.argv[1:] if one in SETS]
    if len(wanted) != 1:
        raise SystemExit(f"quale insieme? uno solo fra: {', '.join(SETS)}")
    name = wanted[0]
    say(f"Dati aperti del Comune di Rimini, «{name}», {datetime.date.today().isoformat()}")
    if (OUT / f"{name}.json.gz").exists() and "--di-nuovo" not in sys.argv:
        say("  già nella repo (per rifarlo: --di-nuovo)")
        return
    try:
        taken(name)
    except (urllib.error.URLError, TimeoutError, ValueError, OSError, KeyError, TypeError) as error:
        raise SystemExit(f"non preso, niente di salvato: {error}") from error


if __name__ == "__main__":
    main()
