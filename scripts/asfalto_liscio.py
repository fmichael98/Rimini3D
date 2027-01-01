#!/usr/bin/env python3
"""Toglie le crepe alla fotografia dell'asfalto e la schiarisce.

La fotografia (`asphalt_02`, Poly Haven, CC0) ha quattro crepe lunghe: su una
strada tornavano uguali ogni tre metri. Qui se ne fa un'altra della stessa
grana coi soli pezzi senza crepe, cuciti lungo il taglio che si vede meno; colore,
rilievo e ombre si tagliano insieme. Crepe, rappezzi e tombini si scrivono poi
strada per strada in `data/osm/pavimentazioni.json`, dove si sono visti.

    python3 scripts/asfalto_liscio.py cartella-con-gli-originali

Scrive in `assets/materials/asphalt`. Stesso ingresso, stesso risultato.
"""
import json, pathlib, sys
import numpy as np
from PIL import Image

LATO, PEZZO, ORLO = 1024, 224, 56
# Dove la fotografia non ha crepe: da x a x, da y a y (oltre 1024 riprende da capo).
PULITI = [(172, 600, 0, 760), (868, 1112, 0, 1024)]
MEZZO = (150.0, 148.0, 144.0)  # il colore medio che deve avere: AS_LAID in worldgen/src/ground.rs

def taglio(errore):
    """La strada meno cara dall'alto in basso, una colonna per riga."""
    costo = errore.copy()
    for y in range(1, len(costo)):
        prima = np.pad(costo[y - 1], 1, constant_values=np.inf)
        costo[y] += np.minimum(np.minimum(prima[:-2], prima[1:-1]), prima[2:])
    strada = [int(costo[-1].argmin())]
    for y in range(len(costo) - 2, -1, -1):
        x = strada[-1]; a = max(x - 1, 0); strada.append(a + int(costo[y, a:x + 2].argmin()))
    return strada[::-1]

def main():
    da = pathlib.Path(sys.argv[1]); a = pathlib.Path(__file__).resolve().parent.parent / "assets/materials/asphalt"
    foto = [np.asarray(Image.open(da / f"{n}.jpg").convert("RGB")).astype(np.float32) for n in ("colore", "normale", "arm")]
    colore = foto[0]; largo = Image.fromarray(colore.astype(np.uint8))
    # Via le chiazze larghe: fra un pezzo e l'altro si vedrebbero.
    piccolo = np.asarray(Image.fromarray(np.tile(colore, (3, 3, 1)).astype(np.uint8)).resize((48, 48), Image.BOX).resize((LATO * 3, LATO * 3), Image.BICUBIC)).astype(np.float32)[LATO:2 * LATO, LATO:2 * LATO]
    colore = colore - piccolo + colore.mean((0, 1)); foto[0] = colore
    tutte = np.concatenate(foto, 2); tutte = np.concatenate([tutte, tutte[:, :256]], 1)
    caso = np.random.default_rng(7); passo = PEZZO - ORLO; quanti = -(-LATO // passo); passi = [round(i * LATO / quanti) for i in range(quanti)]
    fatto = np.zeros((LATO, LATO, 9), np.float32); pieno = np.zeros((LATO, LATO), bool)
    def posti():
        for _ in range(70):
            x0, x1, y0, y1 = PULITI[int(caso.random() < 0.35)]
            yield int(caso.integers(x0, x1 - PEZZO + 1)), int(caso.integers(y0, y1 - PEZZO + 1))
    for y in passi:
        for x in passi:
            righe = (np.arange(PEZZO) + y) % LATO; colonne = (np.arange(PEZZO) + x) % LATO; dove = np.ix_(righe, colonne)
            c_e = pieno[dove]; sotto = fatto[dove]
            scelte = [tutte[j:j + PEZZO, i:i + PEZZO] for i, j in posti()]
            if c_e.any(): pezzo = min(scelte, key=lambda p: float((((p[:, :, :3] - sotto[:, :, :3]) ** 2).sum(2) * c_e).sum()))
            else: pezzo = scelte[0]
            tieni = np.zeros((PEZZO, PEZZO), bool); errore = ((pezzo[:, :, :3] - sotto[:, :, :3]) ** 2).sum(2)
            mezzo = PEZZO // 2
            def bordo(e, m, giu):  # tiene il vecchio di qua dal taglio
                fascia = e[:, :ORLO] if not giu else e[:, -ORLO:]; t = taglio(fascia); r = np.arange(ORLO)
                for k, c in enumerate(t):
                    if giu: m[k, PEZZO - ORLO:][r > c] = True
                    else: m[k, :ORLO][r < c] = True
            if c_e[mezzo, 2]: bordo(errore, tieni, False)
            if c_e[mezzo, -3]: bordo(errore, tieni, True)
            if c_e[2, mezzo]: bordo(errore.T, tieni.T, False)
            if c_e[-3, mezzo]: bordo(errore.T, tieni.T, True)
            tieni &= c_e
            morbido = np.asarray(Image.fromarray((tieni * 255).astype(np.uint8)).resize((PEZZO, PEZZO))).astype(np.float32) / 255
            morbido = (morbido + np.roll(morbido, 1, 0) + np.roll(morbido, -1, 0) + np.roll(morbido, 1, 1) + np.roll(morbido, -1, 1)) / 5; morbido[~c_e] = 0
            fatto[dove] = sotto * morbido[..., None] + pezzo * (1 - morbido[..., None]); pieno[dove] = True
    c = fatto[:, :, :3]; m = c.mean((0, 1)); c = (c - m) * 1.15 + np.array(MEZZO)
    for _ in range(4): c = np.clip(c, 0, 255); c += np.array(MEZZO) - c.mean((0, 1))
    fatto[:, :, :3] = c
    for n, i in (("colore", 0), ("normale", 3), ("arm", 6)):
        Image.fromarray(np.clip(fatto[:, :, i:i + 3] + 0.5, 0, 255).astype(np.uint8)).save(a / f"{n}.jpg", quality=92, subsampling=0)
    fonte = json.loads((a / "fonte.json").read_text()); fonte["file"] = {f"{n}.jpg": (a / f"{n}.jpg").stat().st_size for n in ("colore", "normale", "arm")}
    fonte["modifiche"] = "Senza crepe e schiarita da scripts/asfalto_liscio.py: pezzi della stessa fotografia, ricuciti."
    (a / "fonte.json").write_text(json.dumps(fonte, ensure_ascii=False, indent=2) + "\n")

main()
