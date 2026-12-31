#!/usr/bin/env python3
"""Prepara un dipinto nostro per il muro di piazza sull'Acqua: `assets/materials/mural/`.

Il muro è lungo 26,2 m e alto 3,55; un materiale è un quadrato. Qui il dipinto si taglia in tre strisce, una sotto
l'altra (`MURAL_ROWS` in `crates/materials/src/lib.rs`; `crates/worldgen/src/mural.rs` le rimette in fila sul muro).

I primi metri a ponente stanno in parte sotto il prato: lì ci va il fondo del dipinto, specchiato, e nessuna figura.

Uso:  python3 scripts/murale.py dipinto.png [quanto è largo sul muro, in metri]
"""

import json
import sys
from pathlib import Path

import numpy as np
from PIL import Image

ROOT = Path(__file__).resolve().parent.parent
FOLDER = ROOT / "assets" / "materials" / "mural"
WALL, HIGH = 26.2, 3.55
SIDE, ROWS = 2048, 3
# La parte di ogni striscia che il muro non mostra, sopra e sotto (`MARGIN` in mural.rs).
MARGIN = 0.015


def on_the_wall(painting: Image.Image, wide: float) -> np.ndarray:
    """Il muro intero: il dipinto finisce a levante, e a ponente continua il suo primo tratto specchiato."""
    tall = 1200
    scale = tall / HIGH
    painting = painting.convert("RGB").resize((round(wide * scale), tall), Image.LANCZOS)
    pixels = np.asarray(painting)
    more = round(WALL * scale) - pixels.shape[1]
    return np.concatenate([pixels[:, :more][:, ::-1], pixels], axis=1) if more > 0 else pixels[:, -more:]


def strips(wall: np.ndarray) -> Image.Image:
    square = Image.new("RGB", (SIDE, SIDE))
    edges = np.linspace(0, wall.shape[1], ROWS + 1).round().astype(int)
    rows = np.linspace(0, SIDE, ROWS + 1).round().astype(int)
    for row in range(ROWS):
        room = rows[row + 1] - rows[row]
        margin = round(room * MARGIN)
        strip = Image.fromarray(wall[:, edges[row] : edges[row + 1]]).resize((SIDE, room - 2 * margin), Image.LANCZOS)
        framed = np.pad(np.asarray(strip), ((margin, room - margin - strip.height), (0, 0), (0, 0)), mode="edge")
        square.paste(Image.fromarray(framed), (0, int(rows[row])))
    return square


def main() -> None:
    painting = Image.open(sys.argv[1])
    wide = float(sys.argv[2]) if len(sys.argv) > 2 else 28.4
    colours = strips(on_the_wall(painting, wide))
    FOLDER.mkdir(parents=True, exist_ok=True)
    colours.save(FOLDER / "colore.jpg", quality=90)
    # La pittura è liscia e opaca: niente rilievo suo, niente metallo.
    Image.new("RGB", (SIDE, SIDE), (128, 128, 255)).save(FOLDER / "normale.jpg", quality=80)
    Image.new("RGB", (SIDE, SIDE), (255, 232, 0)).save(FOLDER / "arm.jpg", quality=80)
    source = {
        "superficie": "mural",
        "nome": "Pappagalli in volo",
        "autori": ["Dipinto originale del progetto, fatto con un generatore di immagini (Higgsfield) su una descrizione nostra"],
        "licenza": "GPL-3.0-or-later, come il progetto",
        "nota": "Soggetto inventato: non è, e non imita, l'opera che sta sul muro vero. Preparato da scripts/murale.py.",
        "lato_metri": 1.0,
        "file": {name: (FOLDER / name).stat().st_size for name in ("colore.jpg", "normale.jpg", "arm.jpg")},
    }
    (FOLDER / "fonte.json").write_text(json.dumps(source, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    print(f"{FOLDER}: {source['file']}")


if __name__ == "__main__":
    main()
