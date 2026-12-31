#!/usr/bin/env python3
"""Che cosa pubblica la Regione Emilia-Romagna che serva alla mappa, e che cosa ne arriva su Rimini.

Prima di scaricare un dato nuovo si chiede al servizio che cosa è: come si presenta, con quali
diritti, che celle ha, se il suo rilievo copre davvero la nostra area. Qui si fa solo questo: qualche
decina di richieste piccole (testo, nessuna immagine), una alla volta, e un rapporto da leggere,
`data/regione/servizi.json`. Le condizioni d'uso si leggono comunque sulle pagine del geoportale
(`docs/FONTI.md`): ciò che un servizio dice di sé non basta.

Uso (da un computer collegato, o dal flusso «Fonti Regione»):  python3 scripts/servizi_regione.py
[--di-nuovo]. Se il rapporto c'è già non chiede niente: dal flusso, lo rifà solo chi lo lancia a mano.
"""

from __future__ import annotations

import datetime
import json
import re
import sys
import urllib.error
import urllib.parse

import istantanea_regione as regione

# A generic name: a service has no need to know whose map this is.
regione.USER_AGENT = "open-data-map-client/0.1"
OUT = regione.OUT / "servizi.json"
# The pictures worth asking about, and why.
PICTURES = {
    "public/RER2023_24_NIR": "infrarosso dello stesso volo dell'ortofoto",
    "public/RER2025_26_NIR": "infrarosso del volo più nuovo",
    "public/RER2025_26_RGB": "ortofoto del volo più nuovo",
    "public/RER2022_NIR": "infrarosso del 2022",
    "public/Agea2020_NIR": "infrarosso del 2020",
    "public/Agea2020_RGB": "ortofoto AGEA del 2020 (volo estivo, con le foglie)",
    "public/Cgr2018_NIR": "infrarosso del 2018",
    "public/DtmRER2025_26": "terreno del volo più nuovo",
    "public/DtmRER2022": "terreno a 0,5 m del 2022",
    "public/Dtm_APC_fiumi_2024": "terreno dei fiumi, Protezione civile",
    "public/APC_fiumi_2024_RGB": "ortofoto dei fiumi, Protezione civile",
    "public/DtmTopobatimetrico_Costa2012": "terreno e fondali della costa",
    "public/Volo_IGM_1936": "la città dall'alto prima della guerra",
    "public/VoloGAI1954": "la città dall'alto nel 1954",
}
# Names worth opening in the catalogue of the services: vectors, not pictures.
VECTORS = re.compile(r"dbtr|dbt|idro|fium|acque|argin|veget|verde|suolo|ponti|costa|bosc|forest", re.IGNORECASE)
MOST_FOLDERS, MOST_VECTORS = 30, 14


def asked(address: str, **params: object) -> dict | None:
    """One small question; nothing if the answer is not one."""
    try:
        answer = json.loads(regione.fetch(f"{address}?{urllib.parse.urlencode({**params, 'f': 'json'})}", timeout=60))
    except (urllib.error.URLError, TimeoutError, json.JSONDecodeError, ValueError, OSError) as error:
        regione.say(f"  {address.removeprefix(regione.REST)}: non risponde ({error})")
        return None
    if "error" in answer:
        regione.say(f"  {address.removeprefix(regione.REST)}: {str(answer['error'])[:200]}")
        return None
    return answer


def catalogue() -> list[tuple[str, str]]:
    """Every service the server lists, as (name, kind)."""
    root = asked(regione.REST)
    if root is None:
        return []
    found = [(one["name"], one["type"]) for one in root.get("services", [])]
    folders = root.get("folders", [])
    regione.say(f"  cartelle: {', '.join(folders)}")
    for folder in folders[:MOST_FOLDERS]:
        inside = asked(f"{regione.REST}/{folder}")
        found += [(one["name"], one["type"]) for one in (inside or {}).get("services", [])]
    return found


def footprints(name: str, box: regione.Box) -> list[dict] | None:
    """The surveys of a picture service that touch the area: what they are called, and what they say."""
    south, west, north, east = box
    answer = asked(
        f"{regione.REST}/{name}/ImageServer/query",
        where="Category = 1",
        geometry=f"{west},{south},{east},{north}",
        geometryType="esriGeometryEnvelope",
        inSR=4326,
        spatialRel="esriSpatialRelIntersects",
        returnGeometry="false",
        outFields="*",
    )
    if answer is None:
        return None
    return [{key: value for key, value in (one.get("attributes") or {}).items() if value not in (None, "", " ")} for one in answer.get("features", [])][:12]


def main() -> None:
    if OUT.exists() and "--di-nuovo" not in sys.argv:
        print("già chiesto, il rapporto è nella repo (per rifarlo: --di-nuovo)")
        return
    box = regione.area()
    regione.say(f"Servizi della Regione Emilia-Romagna, {datetime.date.today().isoformat()}")
    services = catalogue()
    regione.say(f"  {len(services)} servizi in elenco")
    pictures = {}
    for name, why in PICTURES.items():
        facts = asked(f"{regione.REST}/{name}/ImageServer")
        if facts is None:
            continue
        kept = {key: facts.get(key) for key in ("pixelSizeX", "pixelSizeY", "bandCount", "bandNames", "pixelType", "capabilities", "maxImageWidth", "maxImageHeight", "minValues", "maxValues")}
        rasters = [one.get("name") for one in facts.get("rasterFunctionInfos") or []]
        surveys = footprints(name, box)
        pictures[name] = {"perché": why, **regione.said(facts), **kept, "funzioni": rasters, "estensione": facts.get("extent"), "rilievi": surveys}
        regione.say(f"  {name}: {facts.get('bandCount')} bande, celle di {facts.get('pixelSizeX')}, rilievi sull'area: {len(surveys or [])}")
    vectors = {}
    for name, kind in [one for one in services if one[1] in ("MapServer", "FeatureServer") and VECTORS.search(one[0])][:MOST_VECTORS]:
        facts = asked(f"{regione.REST}/{name}/{kind}")
        if facts is None:
            continue
        layers = [{key: layer.get(key) for key in ("id", "name", "geometryType", "minScale", "maxScale")} for layer in facts.get("layers", [])]
        vectors[f"{name}/{kind}"] = {
            "descrizione": " ".join(str(facts.get("serviceDescription") or facts.get("description") or "").split())[:400],
            "diritti": " ".join(str(facts.get("copyrightText") or "").split())[:300],
            "capacità": facts.get("capabilities"),
            "formati": facts.get("supportedQueryFormats"),
            "al più": facts.get("maxRecordCount"),
            "strati": layers,
        }
        regione.say(f"  {name}: {len(layers)} strati, capacità {facts.get('capabilities')}")
    OUT.write_text(
        json.dumps(
            {
                "fonte": regione.SOURCE,
                "chiesto": datetime.datetime.now(datetime.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
                "servizi": sorted(f"{name} ({kind})" for name, kind in services),
                "immagini": pictures,
                "vettoriali": vectors,
                "rapporto": regione.report,
            },
            ensure_ascii=False,
            indent=1,
        )
        + "\n",
        encoding="utf-8",
    )
    if regione.GONE:
        raise SystemExit(f"i servizi hanno smesso di rispondere ({regione.GONE[0]})")


if __name__ == "__main__":
    main()
