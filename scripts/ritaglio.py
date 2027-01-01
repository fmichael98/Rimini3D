#!/usr/bin/env python3
"""Ritaglia dall'istantanea un pezzo di città, per guardarlo in fretta.

Rimini intera nel browser senza scheda video ci mette minuti a comparire; un
ritaglio di 200 m in due secondi. Lo script scrive in `target/ritaglio/` una
piccola istantanea con accanto gli stessi file dell'intera (correzioni,
pavimentazioni, dati della Regione), e una cartella `web/` pronta da servire.

    python3 scripts/ritaglio.py 73 -172 190      # est, nord (metri dal centro della mappa), raggio
    cargo run -p rimini-tools -- web --file target/ritaglio/osm/centro.osm.json \
        --materials assets/materials --output target/ritaglio/web/dati
    python3 -m http.server --directory target/ritaglio/web

Attenzione: il centro della pianta è il mezzo degli edifici *del ritaglio*, non
quello di Rimini: le coordinate dei punti di vista cambiano. Lo script dice di
quanto; nella pagina, `citta.json` ha la nuova `origine`.

I file di `data/osm` qui sono COPIE: una prova fatta nel ritaglio non tocca la
città, e dopo aver cambiato i dati veri si rilancia lo script.
"""

from __future__ import annotations

import gzip
import json
import math
import os
import pathlib
import shutil
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
OUT = ROOT / "target" / "ritaglio"
WHOLE = ROOT / "data" / "osm" / "centro-storico.osm.json.gz"
BESIDE = ("correzioni.json", "pavimentazioni.json", "alberi.json", "sui-tetti.json", "insegne.json")


def link(target: pathlib.Path, at: pathlib.Path) -> None:
    if at.is_symlink() or at.exists():
        at.unlink()
    os.symlink(target, at)


def copy(source: pathlib.Path, at: pathlib.Path) -> None:
    """A copy, never a link: who tries something out in the cutting must not write into the data of the town."""
    if at.is_symlink() or at.exists():
        at.unlink()
    shutil.copyfile(source, at)


def buildings_middle(elements: list[dict]) -> tuple[float, float] | None:
    """The middle of the buildings, as the reader of the map takes it for the origin of the plan."""
    points = []
    for element in elements:
        if "building" not in element.get("tags", {}):
            continue
        rings = [element.get("geometry", [])] + [member.get("geometry", []) for member in element.get("members", [])]
        points += [point for ring in rings for point in ring if point]
    if not points:
        return None
    lats, lons = [point["lat"] for point in points], [point["lon"] for point in points]
    return (min(lats) + max(lats)) / 2, (min(lons) + max(lons)) / 2


def main() -> None:
    if len(sys.argv) != 4:
        sys.exit(__doc__)
    east, north, radius = (float(value) for value in sys.argv[1:4])
    with gzip.open(WHOLE) as packed:
        osm = json.load(packed)
    middle = buildings_middle(osm["elements"])
    if middle is None:
        sys.exit("l'istantanea non ha edifici")
    lat0, lon0 = middle
    metres_east = 111_320.0 * math.cos(math.radians(lat0))
    metres_north = 110_950.0

    def near(element: dict) -> bool:
        if element["type"] == "node":
            x, y = (element["lon"] - lon0) * metres_east, (element["lat"] - lat0) * metres_north
            # The node that names the town stays, wherever it is.
            return abs(x - east) < radius and abs(y - north) < radius or element.get("tags", {}).get("place") == "city"
        bounds = element.get("bounds")
        if not bounds:
            return False
        west_, east_ = (bounds["minlon"] - lon0) * metres_east, (bounds["maxlon"] - lon0) * metres_east
        south_, north_ = (bounds["minlat"] - lat0) * metres_north, (bounds["maxlat"] - lat0) * metres_north
        return east_ > east - radius and west_ < east + radius and north_ > north - radius and south_ < north + radius

    osm["elements"] = [element for element in osm["elements"] if near(element)]
    (OUT / "osm").mkdir(parents=True, exist_ok=True)
    (OUT / "web").mkdir(parents=True, exist_ok=True)
    (OUT / "osm" / "centro.osm.json").write_text(json.dumps(osm), encoding="utf-8")
    for name in BESIDE:
        copy(ROOT / "data" / "osm" / name, OUT / "osm" / name)
    link(ROOT / "data" / "regione", OUT / "regione")
    for entry in (ROOT / "web").iterdir():
        if entry.name != "dati":
            link(entry, OUT / "web" / entry.name)
    new = buildings_middle(osm["elements"])
    print(f"{len(osm['elements'])} elementi in {OUT / 'osm' / 'centro.osm.json'}")
    if new is not None:
        shift = ((new[1] - lon0) * metres_east, (new[0] - lat0) * metres_north)
        print("correzioni e altri dati sono copie: se cambi data/osm, rilancia lo script")
        print(f"il centro della pianta si sposta di {shift[0]:.1f} m a est e {shift[1]:.1f} m a nord: togli questi numeri alle coordinate di Rimini intera")


if __name__ == "__main__":
    main()
