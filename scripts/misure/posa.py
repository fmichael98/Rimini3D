#!/usr/bin/env python3
"""Da dove è stata scattata una fotografia, e quanto misura ciò che vi si vede (docs/MANUALE.md §4).

Uso:
  posa.py punti.json                      trova la macchina e dice quanto sbaglia ogni punto
  posa.py punti.json --piano A B          in più, legge i punti «da_leggere» sul muro verticale fra A e B
  posa.py --prova                         si controlla da solo su una fotografia inventata

punti.json:
  {"immagine": [larghezza, altezza],
   "noti": {"spigolo est, gronda": {"metri": [est, nord, quota], "pixel": [x, y]}, …},   almeno 6
   "da_leggere": {"davanzale": [x, y], …},
   "inizio": [est, nord, quota]}          facoltativo: più o meno dove stava chi ha scattato

I pixel si contano dall'angolo in alto a sinistra. Le quote sono sul mare. Serve numpy e scipy.
"""
import json
import sys

import numpy as np
from scipy.optimize import least_squares


def assi(bussola, su, storta):
    """Le tre direzioni della macchina: destra, alto, avanti (gradi; bussola da nord in senso orario)."""
    b, s, r = np.radians([bussola, su, storta])
    avanti = np.array([np.sin(b) * np.cos(s), np.cos(b) * np.cos(s), np.sin(s)])
    destra = np.array([np.cos(b), -np.sin(b), 0.0])
    alto = np.cross(destra, avanti)
    return np.array([destra * np.cos(r) + alto * np.sin(r), alto * np.cos(r) - destra * np.sin(r), avanti])


def proietta(posa, punti, lati):
    """Dove cadono dei punti in metri: posa = est, nord, quota, bussola, su, storta, focale (in lati maggiori)."""
    c = (np.atleast_2d(punti) - posa[:3]) @ assi(*posa[3:6]).T
    f = posa[6] * max(lati)
    z = np.where(np.abs(c[:, 2]) < 1e-6, 1e-6, c[:, 2])
    return np.stack([lati[0] / 2 + f * c[:, 0] / z, lati[1] / 2 - f * c[:, 1] / z], 1), c[:, 2]


def risolvi(metri, pixel, lati, inizio=None):
    metri, pixel = np.asarray(metri, float), np.asarray(pixel, float)
    mezzo = metri.mean(0)

    def scarti(q):
        visti, davanti = proietta(q, metri, lati)
        return np.r_[((visti - pixel) / 3).ravel(), np.minimum(davanti, 0.5) - 0.5, q[5] / 5, (q[6] - 0.8) / 0.6]

    prove = [inizio] if inizio is not None else [mezzo + [d * np.sin(a), d * np.cos(a), 0] for d in (12, 35) for a in np.arange(0, 6.28, 0.52)]
    migliore = None
    for da in prove:
        verso = mezzo - da
        q0 = [*da, np.degrees(np.arctan2(verso[0], verso[1])), np.degrees(np.arctan2(verso[2], np.hypot(*verso[:2]))), 0, 0.8]
        r = least_squares(scarti, q0, loss="soft_l1", x_scale=[1, 1, 1, 5, 5, 5, 0.1], max_nfev=300)
        if (proietta(r.x, metri, lati)[1] > 0).all() and (migliore is None or r.cost < migliore.cost):
            migliore = r
    if migliore is None:
        raise SystemExit("nessuna posa mette tutti i punti davanti alla macchina: controlla i punti")
    return migliore.x


def sul_muro(posa, pixel, a, b, lati):
    """Un pixel portato sul muro verticale fra a e b: metri lungo il muro da a, quota, e quanto si vede di scorcio."""
    f = posa[6] * max(lati)
    raggio = np.array([(pixel[0] - lati[0] / 2) / f, (lati[1] / 2 - pixel[1]) / f, 1]) @ assi(*posa[3:6])
    lungo = np.array([b[0] - a[0], b[1] - a[1]]) / np.hypot(b[0] - a[0], b[1] - a[1])
    fuori = np.array([lungo[1], -lungo[0], 0])
    t = fuori @ (np.array([*a[:2], 0]) - posa[:3] * [1, 1, 0]) / (fuori @ raggio)
    p = posa[:3] + raggio * t
    return (p[:2] - a[:2]) @ lungo, p[2], abs(fuori @ raggio) / np.linalg.norm(raggio)


def prova():
    lati, vera = (2000, 1500), np.array([3.0, -14.0, 5.6, 12.0, 8.0, 1.0, 0.75])
    muro = [(x, 0.0, z) for x in (-6, 0, 9) for z in (4.0, 9.5, 14.0)] + [(9, 7, 4.0), (9, 7, 14.0)]
    pixel, _ = proietta(vera, muro, lati)
    pixel += np.random.default_rng(1).normal(0, 1.0, pixel.shape)
    q = risolvi(muro, pixel, lati)
    assert np.hypot(*(q[:2] - vera[:2])) < 0.4 and abs(q[6] - vera[6]) < 0.03, q
    dove, _ = proietta(vera, [(4.0, 0.0, 11.0)], lati)
    s, quota, _ = sul_muro(q, dove[0], (-6, 0), (9, 0), lati)
    assert abs(s - 10.0) < 0.05 and abs(quota - 11.0) < 0.05, (s, quota)
    print("la prova torna: macchina entro 40 cm, misura sul muro entro 5 cm")


def main():
    if "--prova" in sys.argv:
        return prova()
    if len(sys.argv) < 2:
        raise SystemExit(__doc__)
    d = json.load(open(sys.argv[1], encoding="utf-8"))
    lati, noti = d["immagine"], d["noti"]
    if len(noti) < 6:
        raise SystemExit("servono almeno sei punti noti, non tutti sullo stesso muro")
    q = risolvi([p["metri"] for p in noti.values()], [p["pixel"] for p in noti.values()], lati, d.get("inizio"))
    print(f"macchina a est {q[0]:.2f}, nord {q[1]:.2f}, quota {q[2]:.2f}; guarda a {q[3] % 360:.1f} gradi, in su {q[4]:.1f}; focale {q[6] * 36:.0f} mm (equivalenti)")
    visti, _ = proietta(q, [p["metri"] for p in noti.values()], lati)
    scarto = np.hypot(*(visti - [p["pixel"] for p in noti.values()]).T)
    for nome, s in sorted(zip(noti, scarto), key=lambda v: -v[1]):
        print(f"  {s:6.1f} pixel  {nome}")
    print(f"scarto mediano {np.median(scarto):.1f} pixel")
    if "--piano" in sys.argv:
        a, b = (noti[n]["metri"] for n in sys.argv[sys.argv.index("--piano") + 1:][:2])
        for nome, p in d.get("da_leggere", {}).items():
            s, quota, scorcio = sul_muro(q, p, a, b, lati)
            print(f"  {nome}: a {s:.2f} m, quota {quota:.2f}" + ("  (molto di scorcio: poco sicura)" if scorcio < 0.2 else ""))


main()
