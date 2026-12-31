#!/usr/bin/env python3
"""Scarica da OpenStreetMap l'istantanea del centro storico e la salva nella repo.

Usa solo la libreria standard. Si lancia a mano dalla radice della repo
(`python3 scripts/istantanea_osm.py`) oppure dal flusso "Dati OSM" di GitHub.

Una sola richiesta al server Overpass, con il nome del progetto nello
User-Agent come chiedono le sue regole d'uso; se il server è occupato si
aspetta e si riprova poche volte. Il risultato è controllato prima di
sostituire il file esistente: una risposta vuota o troncata non entra nella
repo.

I dati sono (c) OpenStreetMap contributors, licenza ODbL 1.0.
"""

import gzip
import json
import pathlib
import sys
import time
import urllib.error
import urllib.parse
import urllib.request

ROOT = pathlib.Path(__file__).resolve().parent.parent
QUERY = ROOT / "data" / "osm" / "centro-storico.overpassql"
SNAPSHOT = ROOT / "data" / "osm" / "centro-storico.osm.json.gz"
SUMMARY = ROOT / "data" / "osm" / "centro-storico.txt"
ENDPOINT = "https://overpass-api.de/api/interpreter"
USER_AGENT = "rimini-game/0.1 (+https://github.com/fmichael98/Rimini3D)"
WAITS = [0, 45, 120, 300]
# Below these numbers the answer is not the historic centre: refuse it.
MINIMUM = {"buildings": 1500, "streets": 300}


def download(query: str) -> dict:
    body = urllib.parse.urlencode({"data": query}).encode()
    last = None
    for wait in WAITS:
        if wait:
            print(f"server occupato ({last}); riprovo tra {wait} s", flush=True)
            time.sleep(wait)
        request = urllib.request.Request(ENDPOINT, data=body, headers={"User-Agent": USER_AGENT})
        try:
            with urllib.request.urlopen(request, timeout=400) as answer:
                return json.load(answer)
        except urllib.error.HTTPError as error:
            last = f"HTTP {error.code}"
            if error.code not in (429, 502, 503, 504):
                raise
        except (urllib.error.URLError, TimeoutError, json.JSONDecodeError) as error:
            last = str(error)
    raise SystemExit(f"Overpass non risponde: {last}")


def tagged(element: dict, key: str) -> bool:
    return key in element.get("tags", {})


def main() -> None:
    data = download(QUERY.read_text(encoding="utf-8"))
    remark = data.get("remark", "")
    if remark:
        # Overpass reports a query that ran out of time or memory here.
        raise SystemExit(f"risposta incompleta: {remark}")
    elements = data.get("elements", [])
    counts = {
        "nodes": sum(1 for e in elements if e["type"] == "node"),
        "ways": sum(1 for e in elements if e["type"] == "way"),
        "relations": sum(1 for e in elements if e["type"] == "relation"),
        "buildings": sum(1 for e in elements if tagged(e, "building")),
        "building parts": sum(1 for e in elements if tagged(e, "building:part")),
        "streets": sum(1 for e in elements if e["type"] == "way" and tagged(e, "highway")),
        "trees": sum(1 for e in elements if e.get("tags", {}).get("natural") == "tree"),
        "with height": sum(1 for e in elements if tagged(e, "height")),
        "with levels": sum(1 for e in elements if tagged(e, "building:levels")),
    }
    for name, least in MINIMUM.items():
        if counts[name] < least:
            raise SystemExit(f"troppo pochi dati ({name}: {counts[name]} < {least}): non salvo")

    compact = json.dumps(data, ensure_ascii=False, separators=(",", ":")).encode("utf-8")
    # mtime=0: the same data gives the same file, byte for byte.
    with open(SNAPSHOT, "wb") as raw, gzip.GzipFile(fileobj=raw, mode="wb", compresslevel=9, mtime=0) as packed:
        packed.write(compact)

    base = data.get("osm3s", {}).get("timestamp_osm_base", "?")
    lines = [
        "Istantanea di OpenStreetMap per il centro storico di Rimini",
        "(c) OpenStreetMap contributors, Open Database License (ODbL) 1.0",
        "https://www.openstreetmap.org/copyright",
        "",
        f"dati aggiornati al: {base}",
        f"server: {ENDPOINT}",
        f"richiesta: data/osm/{QUERY.name}",
        f"file: data/osm/{SNAPSHOT.name} ({SNAPSHOT.stat().st_size} byte, {len(compact)} da aperto)",
        "",
    ]
    lines += [f"{name}: {count}" for name, count in counts.items()]
    SUMMARY.write_text("\n".join(lines) + "\n", encoding="utf-8")
    print("\n".join(lines))


if __name__ == "__main__":
    try:
        main()
    except urllib.error.HTTPError as error:
        sys.exit(f"Overpass ha rifiutato la richiesta: HTTP {error.code} {error.reason}")
