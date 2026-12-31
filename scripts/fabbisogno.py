#!/usr/bin/env python3
"""Scrive l'elenco delle facciate di cui mancano fotografie (`fabbisogno.json`), per l'app di rilievo
`Rimini_3D_Contributor`: chi va sul posto vede in rosso i muri da fotografare e in verde quelli già misurati.

Versione provvisoria, fatta coi dati della repo senza passare dal nucleo in Rust (lo farà `rimini-tools`):
- gli edifici entro un raggio dai centri su cui si lavora;
- di ognuno il contorno, l'altezza (modello della Regione, dove c'è) e i muri: i lati del contorno, uniti
  quando proseguono dritti;
- lo stato di ogni muro: `fatto` se è il fronte misurato di un palazzo (`front:*` nelle correzioni) o un
  monumento misurato, `non_serve` se sta contro un altro edificio, `manca` altrimenti;
- le strade coi nomi e i luoghi, per la minimappa.

Uso:  python3 scripts/fabbisogno.py [uscita.json]
Il formato è descritto in `docs/CONTRATTO.md` della repo `Rimini_3D_Contributor` (versione 1).
"""

import gzip
import json
import math
import sys
from pathlib import Path

RADICE = Path(__file__).resolve().parent.parent
LAT0, LON0 = 44.0607998, 12.5676146
EX, NY = 111320 * math.cos(math.radians(LAT0)), 110950

# I centri su cui si lavora: nome, est, nord (metri dall'origine), raggio.
CENTRI = [
    ("Piazza Cavour", -133.0, -9.0, 170.0),
    ("Arco d'Augusto", 282.0, -433.0, 170.0),
    ("Ponte di Tiberio", -288.0, 286.0, 170.0),
    ("Stazione", 501.0, 348.0, 190.0),
]
# Due lati che cambiano direzione meno di così sono lo stesso muro.
STESSO_MURO = math.radians(9)
# Un muro più corto di così non è una facciata da fotografare.
MURO_MINIMO = 2.5
# Mezzo angolo di campo orizzontale di un telefono tenuto in orizzontale, con un po' di margine.
MEZZO_CAMPO = math.radians(30)


def piano(lat, lon):
    return ((lon - LON0) * EX, (lat - LAT0) * NY)


def gradi(est, nord):
    return (round(LAT0 + nord / NY, 7), round(LON0 + est / EX, 7))


def area(anello):
    return 0.5 * sum(a[0] * b[1] - b[0] * a[1] for a, b in zip(anello, anello[1:] + anello[:1]))


def dentro(punto, anello):
    x, y = punto
    conta = False
    for (x1, y1), (x2, y2) in zip(anello, anello[1:] + anello[:1]):
        if (y1 > y) != (y2 > y) and x < x1 + (y - y1) * (x2 - x1) / (y2 - y1):
            conta = not conta
    return conta


def anelli_di(elemento):
    """Gli anelli esterni di un edificio, in metri, in senso antiorario, senza il punto ripetuto."""
    if elemento["type"] == "way":
        grezzi = [elemento.get("geometry", [])]
    else:
        grezzi = [m.get("geometry", []) for m in elemento.get("members", []) if m.get("role") == "outer"]
    anelli = []
    for grezzo in grezzi:
        punti = [piano(p["lat"], p["lon"]) for p in grezzo]
        if len(punti) >= 4 and math.dist(punti[0], punti[-1]) < 0.01:
            punti = punti[:-1]
            if area(punti) < 0:
                punti.reverse()
            if abs(area(punti)) > 6.0:
                anelli.append(punti)
    return anelli


def muri_di(anello):
    """I lati del contorno uniti quando proseguono dritti: (da, a) in metri."""
    quanti = len(anello)
    direzione = lambda i: math.atan2(anello[(i + 1) % quanti][1] - anello[i][1], anello[(i + 1) % quanti][0] - anello[i][0])
    svolta = lambda i: abs((direzione(i) - direzione(i - 1) + math.pi) % (2 * math.pi) - math.pi)
    spigoli = [i for i in range(quanti) if svolta(i) > STESSO_MURO]
    if len(spigoli) < 3:
        spigoli = list(range(quanti))
    return [(anello[a], anello[b]) for a, b in zip(spigoli, spigoli[1:] + spigoli[:1])]


def main():
    uscita = Path(sys.argv[1]) if len(sys.argv) > 1 else RADICE / "target" / "fabbisogno.json"
    mappa = json.load(gzip.open(RADICE / "data/osm/centro-storico.osm.json.gz"))["elements"]
    altezze = json.load(gzip.open(RADICE / "data/regione/edifici.json.gz"))["edifici"]
    correzioni = json.load(open(RADICE / "data/osm/correzioni.json"))

    tutti = []  # (chiave, tag, anello)
    for elemento in mappa:
        chiave = f"{elemento['type']}/{elemento['id']}"
        tag = dict(elemento.get("tags", {}))
        tag.update({k: v for k, v in correzioni.get(chiave, {}).items() if not k.startswith("_")})
        if "building" not in tag or tag.get("location") == "underground":
            continue
        for anello in anelli_di(elemento):
            tutti.append((chiave, tag, anello))
    scatole = [(min(p[0] for p in a), min(p[1] for p in a), max(p[0] for p in a), max(p[1] for p in a)) for _, _, a in tutti]

    def occupato(punto, tranne):
        for indice, (_, _, anello) in enumerate(tutti):
            if indice == tranne:
                continue
            x0, y0, x1, y1 = scatole[indice]
            if x0 <= punto[0] <= x1 and y0 <= punto[1] <= y1 and dentro(punto, anello):
                return True
        return False

    edifici = []
    # Un elemento con più anelli (una relazione) compare una volta per anello: i suoi muri si contano di
    # seguito, così `id` + `n` riconosce un muro solo.
    gia_contati, parti = {}, {}
    for indice, (chiave, tag, anello) in enumerate(tutti):
        primo = gia_contati.get(chiave, 0)
        lati = muri_di(anello)
        gia_contati[chiave] = primo + len(lati)
        parti[chiave] = parti.get(chiave, 0) + 1
        parte = parti[chiave]
        cx = sum(p[0] for p in anello) / len(anello)
        cy = sum(p[1] for p in anello) / len(anello)
        centro = next((nome for nome, est, nord, raggio in CENTRI if math.hypot(cx - est, cy - nord) <= raggio), None)
        if centro is None:
            continue
        misura = altezze.get(chiave, {})
        try:
            scritta = float(str(tag.get("height", "")).replace(",", ".").split()[0])
        except (ValueError, IndexError):
            scritta = None
        gronda = scritta or misura.get("p50") or 9.0
        verso_fronte = None
        if "front:direction" in tag:
            try:
                verso_fronte = float(tag["front:direction"])
            except ValueError:
                verso_fronte = None
        come_il_fronte = tag.get("front:sides") == "like"
        muri = []
        for numero, (da, a) in enumerate(lati, start=primo):
            lungo = math.dist(da, a)
            if lungo < MURO_MINIMO:
                continue
            lungo_x, lungo_y = (a[0] - da[0]) / lungo, (a[1] - da[1]) / lungo
            fuori = (lungo_y, -lungo_x)  # contorno antiorario: l'esterno è a destra
            guarda = math.degrees(math.atan2(fuori[0], fuori[1])) % 360
            mezzo = ((da[0] + a[0]) / 2, (da[1] + a[1]) / 2)
            # Contro un altro edificio: tre punti appena fuori dal muro, tutti dentro a un vicino.
            prove = [(da[0] + (a[0] - da[0]) * t + fuori[0] * 0.8, da[1] + (a[1] - da[1]) * t + fuori[1] * 0.8) for t in (0.25, 0.5, 0.75)]
            contro = sum(occupato(p, indice) for p in prove)
            nota = ""
            if contro == 3:
                stato = "non_serve"
            elif verso_fronte is not None and abs((guarda - verso_fronte + 180) % 360 - 180) < 12 and lungo > 8:
                stato = "fatto"
            else:
                stato = "manca"
                if verso_fronte is not None:
                    nota = "fianco o retro di un palazzo col fronte già misurato: finestre e particolari mai visti" if come_il_fronte else "fianco o retro: mai visto"
            muro = {
                "n": numero,
                "da": gradi(*da),
                "a": gradi(*a),
                "lunghezza": round(lungo, 1),
                "guarda": round(guarda, 1),
                "stato": stato,
                "priorita": 1 if tag.get("name") else 2,
            }
            if nota:
                muro["nota"] = nota
            if stato == "manca":
                # Dove mettersi: di fronte, lontano quanto serve per farcela stare tutta, finché c'è posto.
                serve = max(6.0, min(45.0, (lungo / 2) / math.tan(MEZZO_CAMPO)))
                passo = serve
                while passo > 3.0:
                    punto = (mezzo[0] + fuori[0] * passo, mezzo[1] + fuori[1] * passo)
                    libero = not occupato(punto, -1) and not any(
                        occupato((mezzo[0] + fuori[0] * s, mezzo[1] + fuori[1] * s), -1) for s in (passo * 0.33, passo * 0.66)
                    )
                    if libero:
                        muro["da_dove"] = gradi(*punto)
                        muro["tutta"] = passo >= serve - 0.5
                        break
                    passo -= 1.5
            muri.append(muro)
        if not muri:
            continue
        edificio = {
            "id": chiave,
            "centro": centro,
            "contorno": [gradi(*p) for p in anello],
            "suolo": misura.get("suolo"),
            "gronda": round(float(gronda), 1),
            "altezza_misurata": "p50" in misura,
            "muri": muri,
        }
        if tag.get("name"):
            edificio["nome"] = tag["name"]
        if parte > 1 or sum(1 for altra, _, _ in tutti if altra == chiave) > 1:
            edificio["parte"] = parte
        edifici.append(edificio)

    strade, luoghi = [], []
    for elemento in mappa:
        tag = elemento.get("tags", {})
        if elemento["type"] == "way" and "highway" in tag and "geometry" in elemento:
            punti = [piano(p["lat"], p["lon"]) for p in elemento["geometry"]]
            if any(math.hypot(x - est, y - nord) <= raggio + 40 for x, y in punti for _, est, nord, raggio in CENTRI):
                strada = {"tipo": tag["highway"], "punti": [gradi(*p) for p in punti]}
                if tag.get("name"):
                    strada["nome"] = tag["name"]
                strade.append(strada)
    for nome, est, nord, raggio in CENTRI:
        lat, lon = gradi(est, nord)
        luoghi.append({"nome": nome, "lat": lat, "lon": lon, "raggio": raggio})

    conta = {}
    for edificio in edifici:
        for muro in edificio["muri"]:
            conta[muro["stato"]] = conta.get(muro["stato"], 0) + 1
    documento = {
        "versione": 1,
        "provvisorio": True,
        "origine": {"lat": LAT0, "lon": LON0},
        "fonti": "Contorni e strade © OpenStreetMap contributors (ODbL); altezze: Regione Emilia-Romagna (CC BY 4.0)",
        "centri": luoghi,
        "edifici": edifici,
        "strade": strade,
    }
    uscita.parent.mkdir(parents=True, exist_ok=True)
    uscita.write_text(json.dumps(documento, ensure_ascii=False, separators=(",", ":")) + "\n")
    print(f"{len(edifici)} edifici, muri {conta}, {len(strade)} strade -> {uscita} ({uscita.stat().st_size // 1024} kB)")


if __name__ == "__main__":
    main()
