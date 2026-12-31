#!/usr/bin/env python3
"""Le banchine basse del porto canale, ricavate dalle quote del laser della Regione.

`data/regione/rive.json.gz` dice quanto è alto il suolo ogni mezzo metro lungo l'acqua (DTM 0,5 m RER 2023-24,
CC BY 4.0). Qui se ne leggono le sezioni di traverso alla riva, una ogni quattro metri: a che quota sta la
banchina, dove finisce contro il muro (a mezza altezza del salto), dove invece dietro c'è un pendio (dal piede
al ciglio). Ne escono le liste `banchine` e `terrazze` (le alzate dei prati attorno al bacino) sotto `way/113883622`
in `data/osm/correzioni.json`, che il gioco legge (`crates/osm/src/quays.rs`; che cosa vuol dire ogni parola è in `docs/DATI.md`).

Ciò che il laser non può dire è scritto a mano nelle tabelle qui sotto, col suo perché: la passerella, il
moletto, la rampa del Borgo, il posto delle scale contro il muro.

Uso:  python3 scripts/banchine_regione.py            riscrive la lista nelle correzioni
      python3 scripts/banchine_regione.py --stampa   dice solo che cosa ha letto (serve numpy)
"""

from __future__ import annotations

import gzip
import json
import math
import pathlib
import sys

import numpy as np

ROOT = pathlib.Path(__file__).resolve().parent.parent
CORRECTIONS = ROOT / "data" / "osm" / "correzioni.json"
WATER = "way/113883622"
# The middle of the map, and metres for a degree, as everywhere in the project.
LAT, LON = 44.0607998, 12.5676146
NORTH, EAST = 110_950.0, 111_320.0 * math.cos(math.radians(LAT))

# Il bordo dell'acqua di OpenStreetMap, tratto per tratto (metri est e nord dal centro della mappa). Le stazioni
# si contano lungo il tratto, le distanze da lui verso la terra.
CITY = ((-209.5, 332.0), (-70.1, 443.6), -1)
RUINS = ((-65.7, 438.7), (72.2, 577.7), -1)
BORGO = ((-233.0, 361.6), (-66.5, 496.0), +1)
# La ringhiera dell'assito (`nuovo/ringhiera-assito`): dove c'è, la banchina arriva fin sotto di lei. Dal vero
# l'assito sporge di circa un metro oltre il muro; qui il muro sta a filo.
RAILING = [(-221.6, 310.1), (-218.0, 313.8), (-186.2, 343.9), (-181.1, 349.4), (-159.0, 362.3)]
BEFORE_THE_RAILING = 0.15
# La banchina comincia un poco sull'acqua, così il suo bordo è quello dell'acqua e non resta un filo di terra.
OVER_THE_WATER = -1.0

SOURCE = (
    "Quote e piede del muro dal modello del terreno 2023-24 della Regione Emilia-Romagna (laser, celle di 0,5 m, "
    "CC BY 4.0: data/regione/rive.json.gz), lette ogni 4 m da scripts/banchine_regione.py: quota ±0,05 m, muro "
    "±0,4 m."
)
STONES = "selciato #93897f"
WALL_BORGO, WALL_CITY = "brick #b1896a", "brick #b9a585"


class Ground:
    """The heights of the laser, asked in metres from the middle of the map."""

    def __init__(self) -> None:
        with gzip.open(ROOT / "data" / "regione" / "rive.json.gz") as file:
            grid = json.load(file)
        self.grid = grid
        cells = [math.nan if value is None else value / 100 for value in grid["quote_cm"]]
        self.cells = np.array(cells).reshape(grid["righe"], grid["colonne"])

    def at(self, places: np.ndarray) -> np.ndarray:
        grid = self.grid
        lon, lat = LON + places[..., 0] / EAST, LAT + places[..., 1] / NORTH
        column = np.floor((lon - grid["ovest"]) / (grid["est"] - grid["ovest"]) * grid["colonne"]).astype(int)
        row = np.floor((grid["nord"] - lat) / (grid["nord"] - grid["sud"]) * grid["righe"]).astype(int)
        inside = (column >= 0) & (row >= 0) & (column < grid["colonne"]) & (row < grid["righe"])
        heights = np.full(column.shape, math.nan)
        heights[inside] = self.cells[row[inside], column[inside]]
        return heights


class Bank:
    """A stretch of the edge of the water: so many metres along it, so many inland."""

    def __init__(self, start: tuple, end: tuple, hand: int) -> None:
        self.start = np.array(start)
        ahead = np.array(end) - self.start
        self.length = float(np.hypot(*ahead))
        self.along = ahead / self.length
        self.inland = np.array([-self.along[1], self.along[0]]) * hand

    def at(self, along: float, inland: float) -> np.ndarray:
        return self.start + self.along * along + self.inland * inland

    def of(self, place: tuple) -> tuple[float, float]:
        from_start = np.array(place) - self.start
        return float(from_start @ self.along), float(from_start @ self.inland)

    def profile(self, ground: Ground, along: float) -> tuple[np.ndarray, np.ndarray]:
        """The heights inland of a station, the middle ones of what lies a metre and a quarter either way."""
        inland = np.arange(0.0, 26.01, 0.25)
        aside = np.arange(-1.25, 1.26, 0.5)
        places = self.start + np.multiply.outer(along + aside, self.along)[:, None] + np.multiply.outer(inland, self.inland)
        return inland, np.nanmedian(ground.at(places), axis=0)


def crossed(inland: np.ndarray, heights: np.ndarray, level: float) -> float:
    """How far inland the ground first comes up to a level."""
    index = int(np.argmax(heights >= level))
    if index == 0:
        return float(inland[0])
    share = (level - heights[index - 1]) / (heights[index] - heights[index - 1])
    return float(inland[index - 1] + share * (inland[index] - inland[index - 1]))


def section(ground: Ground, bank: Bank, along: float) -> dict:
    """What one section says: level of the quay, wall (half way up the jump), foot and brink of the rise."""
    inland, heights = bank.profile(ground, along)
    quay = float(np.nanmedian(heights[(inland >= 1.0) & (inland <= 3.0)]))
    first = int(np.argmax(heights > quay + 1.2))
    beyond = (inland > inland[first] + 2) & (inland < inland[first] + 7)
    town = float(np.nanmedian(heights[beyond]))
    wall = crossed(inland, heights, (quay + town) / 2)
    return {
        "s": along,
        "quota": quay,
        "muro": wall,
        "piede": crossed(inland, heights, quay + 0.2),
        "ciglio": crossed(inland, heights, town - 0.35),
        "sotto il muro": float(np.interp(wall - 1.0, inland, heights)),
        "terra": crossed(inland, heights, quay + 0.12),
    }


def calmed(sections: list[dict], key: str) -> None:
    """The middle one of three neighbours: one odd section does not bend the wall."""
    values = [one[key] for one in sections]
    for index in range(1, len(values) - 1):
        sections[index][key] = sorted(values[index - 1 : index + 2])[1]


def sections(ground: Ground, bank: Bank, start: float, end: float, step: float = 4.0) -> list[dict]:
    count = max(2, round((end - start) / step) + 1)
    read = [section(ground, bank, float(along)) for along in np.linspace(start, end, count)]
    for key in ("muro", "piede", "ciglio", "sotto il muro", "terra"):
        calmed(read, key)
    return read


def written(bank: Bank | None, rows: list[tuple]) -> tuple[list, list | None]:
    """Rows of (along, [(inland, height), …], brink or None) as the lines of the corrections; or, without a
    bank for all of them, rows of (its bank, [(along, inland, height), …])."""
    if bank is None:
        lines = [
            {
                "punti": [geo(own.at(*places[index][:2])) for own, places in rows],
                "quote": [round(places[index][2], 2) for _, places in rows],
            }
            for index in range(len(rows[0][1]))
        ]
        return lines, None
    lines = [
        {
            "punti": [geo(bank.at(along, places[index][0])) for along, places, _ in rows],
            "quote": [round(places[index][1], 2) for _, places, _ in rows],
        }
        for index in range(len(rows[0][1]))
    ]
    brinks = [brink for _, _, brink in rows]
    if all(brink is None for brink in brinks):
        return lines, None
    feet = [places[-1][0] for _, places, _ in rows]
    tops = [foot if brink is None else brink for foot, brink in zip(feet, brinks)]
    return lines, [geo(bank.at(row[0], top)) for row, top in zip(rows, tops)]


def geo(place: np.ndarray) -> list[float]:
    return [round(LAT + float(place[1]) / NORTH, 7), round(LON + float(place[0]) / EAST, 7)]


def plan(latitude: float, longitude: float) -> tuple[float, float]:
    return (longitude - LON) * EAST, (latitude - LAT) * NORTH


def railing(bank: Bank, along: float) -> float:
    """How far inland the railing of the boardwalk is, or far away where it is not."""
    places = [bank.of(place) for place in RAILING]
    stations = [place[0] for place in places]
    if not stations[0] <= along <= stations[-1] + 0.5:
        return math.inf
    return float(np.interp(along, stations, [place[1] for place in places]))


def city(ground: Ground) -> list[dict]:
    """The bank of the town, from the landing of the footbridge to the end of the straight stretch."""
    bank = Bank(*CITY)
    inner = lambda along: railing(bank, along) - BEFORE_THE_RAILING
    edge = OVER_THE_WATER
    # Il moletto e l'approdo della passerella: contorno della mappa e dell'ortofoto; approdo a 1,1 m dal laser.
    landing = [
        (-0.5, [(edge, 0.5), (3.0, 0.5)], None),
        (5.6, [(edge, 0.5), (3.0, 0.5)], None),
        (5.85, [(edge, 0.5), (inner(5.85), 0.5)], None),
        (9.5, [(edge, 0.55), (inner(9.5), 0.6)], None),
        (11.5, [(edge, 1.1), (inner(11.5), 1.1)], None),
        (16.0, [(edge, 1.1), (inner(16.0), 1.15)], None),
        (17.7, [(edge, 0.5), (inner(17.7), 0.55)], None),
    ]
    read = [one for one in sections(ground, bank, 18.0, 102.0) if one["s"] > 18.5]
    walk = [landing[-1]]
    walk += [(one["s"], [(edge, one["quota"]), (min(one["muro"], inner(one["s"])), 0.55)], None) for one in read if one["s"] < 45]
    # Un muro che segue la ringhiera gira dove gira lei.
    bends = [bank.of(place)[0] for place in RAILING]
    walk += [(along, [(edge, 0.5), (inner(along), 0.55)], None) for along in bends if 18.5 < along < 45]
    walk.sort(key=lambda row: row[0])
    # Dove le due scale scendono contro il muro il laser vede una scarpata che non c'è: il muro è la ringhiera, poi
    # il filo interno della scala, il pianerottolo di cemento (ortofoto a 20 cm), il muretto dello slargo.
    by_the_stairs = [
        (46.4, inner(46.4)), (52.0, inner(52.0)), (58.4, inner(58.4)), (64.0, 8.7), (64.15, 6.1), (65.0, 5.65),
        (69.0, 4.6), (69.1, 6.55), (75.8, 3.75), (75.95, 3.75), (76.4, 5.0),
    ]
    walk += [(along, [(edge, 0.5), (inland, 0.55)], None) for along, inland in by_the_stairs]
    walk += [(one["s"], [(edge, one["quota"]), (one["muro"], 0.55)], None) for one in read if one["s"] > 77]
    # Più a valle ai piedi del muro c'è terra riportata, da mezzo metro a uno e poco più.
    last = walk[-1]
    earth = [(last[0], [(edge, last[1][0][1]), (last[1][1][0] - 0.6, 0.53), last[1][1]], None)]
    earth += [
        (one["s"], [(edge, one["quota"]), (min(one["terra"], one["muro"] - 0.6), 0.55), (one["muro"], one["sotto il muro"])], None)
        for one in sections(ground, bank, 106.0, bank.length - 0.6)
    ]
    note = " Selciato STIMATO: dall'alto, al sole, si vedono blocchi di pietra grigio-beige (ortofoto a 20 cm)."
    # Oltre lo spigolo la riva gira di qualche grado e rientra; dietro la banchina comincia lo scavo delle mura.
    ruins, end = Bank(*RUINS), bank.length - 0.6
    beyond = [(ruins, [ruins.of(bank.at(end, inland)) + (height,) for inland, height in ((5.6, 0.5), (9.5, 0.5), (12.0, 0.6), (14.9, 0.6))])]
    for along in np.append(np.arange(5.0, 60.0, 4.0), 63.8):
        inland, heights = ruins.profile(ground, float(along))
        far = crossed(inland, heights, 3.0)
        middle = min(8.3, far - 0.7)
        level = lambda place: float(np.interp(place, inland, heights))
        beyond.append((ruins, [(along, edge, 0.5), (along, min(6.2, middle - 0.7), 0.5), (along, middle, level(middle)),
                               (along, far, level(far - 1.0))]))
    return [
        entry("Approdo della passerella galleggiante e moletto, riva della città",
              SOURCE + note + " STIMA: la quota del moletto (il laser non lo vede).", bank, landing, [STONES], WALL_CITY),
        entry("Banchina bassa sotto l'assito e lo slargo di via dei Cavalieri, riva della città",
              SOURCE + note + " Il muro sta a filo della ringhiera dell'assito, che dal vero sporge di circa un metro; accanto "
              "alle due scale segue l'ortofoto a 20 cm (±0,3 m).", bank, walk, [STONES], WALL_CITY),
        entry("Banchina bassa da via dei Cavalieri verso il ponte dei Mille, riva della città",
              SOURCE + note + " La terra ai piedi del muro è misurata; che sia erbosa è una STIMA.", bank, earth,
              [STONES, "prato"], WALL_CITY),
        entry("Banchina bassa davanti alle mura, fino al ponte dei Mille", SOURCE + note + " Dietro, fra le mura e la strada, il "
              "terreno scavato, a grandi piani (±0,3 m), chiaro sull'ortofoto (colore letto lì).", None, beyond, [STONES, "ghiaia #c3b8a2", "ghiaia #c3b8a2"], WALL_CITY),
    ]


def borgo(ground: Ground) -> list[dict]:
    """The bank of Borgo San Giuliano, from beside the landing of the footbridge to the Ponte dei Mille."""
    bank, edge = Bank(*BORGO), OVER_THE_WATER
    gravel = "ghiaia #c8baac"
    rows = [(17.5, [(edge, 0.5), (1.4, 0.52), (9.5, 0.6)], None)]
    for one in sections(ground, bank, 22.0, bank.length - 5.5):
        slope = one["ciglio"] - one["piede"] > 3.0
        foot = one["piede"] if slope else one["muro"]
        rows.append((one["s"], [(edge, 0.5), (min(1.4, foot - 0.8), 0.52), (foot, 0.65)], one["ciglio"] if slope else None))
    rows.append((bank.length - 1.0, [(edge, 0.5), (0.8, 0.52), (2.2, 0.6)], None))
    stones = "Ciglio di blocchi di pietra largo 1,3 m e terra battuta chiara, visti sull'ortofoto a 20 cm (colori letti lì; che sia ghiaia fine o terra stabilizzata è una STIMA)."
    return [
        entry("Banchina bassa del Borgo San Giuliano, dalla passerella al ponte dei Mille", SOURCE + " " + stones +
              " Dove dietro non c'è il muro ma un pendio, il pendio.", bank, rows, [STONES, gravel, "prato"], WALL_BORGO),
    ]


def entry(what: str, note: str, bank: Bank | None, rows: list[tuple], strips: list[str], wall: str) -> dict:
    lines, brink = written(bank, rows)
    made = {"_cosa": what + ".", "_nota": note, "linee": lines}
    if brink is not None:
        made["ciglio"] = brink
    made["di"] = strips if brink is not None else strips[: len(lines) - 1]
    made["muro"] = wall
    return made


def strip(what: str, note: str, middle: list[tuple], heights: list[float], width: float, laid: str, wall: str, **more) -> dict:
    """A strip as wide everywhere along a line that may turn: a footbridge, a ramp."""
    places = [np.array(place) for place in middle]
    sides = ([], [])
    for index, place in enumerate(places):
        ways = []
        if index > 0:
            ways.append(places[index] - places[index - 1])
        if index + 1 < len(places):
            ways.append(places[index + 1] - places[index])
        ways = [way / np.hypot(*way) for way in ways]
        out = sum(np.array([-way[1], way[0]]) for way in ways)
        out = out / np.hypot(*out)
        reach = width / 2 / max(float(out @ np.array([-ways[-1][1], ways[-1][0]])), 0.6)
        sides[0].append(geo(place + out * reach))
        sides[1].append(geo(place - out * reach))
    lines = [{"punti": side, "quote": heights} for side in sides]
    return {"_cosa": what + ".", "_nota": note, "linee": lines, "di": [laid], "muro": wall, **more}


# La rampa del Borgo sull'ortofoto a 20 cm (±0,3 m: la mappa la mette 1,5 m più a ovest e 1 più a sud): da un punto
# dell'approdo, metri lungo la rampa verso ponente e metri di traverso verso le case.
RAMP, RAMP_WAY = np.array((-228.3, 375.4)), np.array((-0.929, -0.370))


def on_the_ramp(along: float, across: float) -> tuple:
    return tuple(RAMP + RAMP_WAY * along + np.array((RAMP_WAY[1], -RAMP_WAY[0])) * across)


def ramp() -> list[dict]:
    """The ramp from the landing of the Borgo up to the street: a flight, a landing where it turns, a flight back, and the way out."""
    note = (
        "Pianta dall'ortofoto della Regione a 20 cm (±0,3 m); percorso di OpenStreetMap (way/771498238, «in salita»). Quote: 1,15 m "
        "all'approdo, circa 3 m in cima alla seconda salita e 3,5 sulla strada, dal laser 2023-24 della Regione (CC BY 4.0), che a metà "
        "della prima salita dà 1,4 e lungo l'uscita sale da 2,9 a 3,5 in 5 m. STIMA: che "
        "salga uguale lungo tutto il percorso, il pavimento, i muri di mattoni."
    )

    def piece(what: str, lines: list, *heights: list) -> dict:
        places = [[geo(np.array(on_the_ramp(*at))) for at in line] for line in lines]
        lines = [{"punti": line, "quote": heights[index % len(heights)]} for index, line in enumerate(places)]
        return {"_cosa": what, "_nota": note, "linee": lines, "di": ["lastre #b9b2a6"], "muro": WALL_BORGO}

    return [
        piece("Rampa dall'approdo del Borgo alla via: la prima salita, lungo l'acqua.",
              [[(4.0, -2.8), (12.0, -2.8)], [(4.0, 0.35), (12.0, 0.35)]], [1.15, 2.05]),
        piece("Rampa dall'approdo del Borgo alla via: il ripiano dove gira.",
              [[(12.0, -2.8), (15.4, -2.8)], [(12.0, 2.5), (15.4, 2.5)]], [2.05, 2.05]),
        piece("Rampa dall'approdo del Borgo alla via: la seconda salita, sotto le case.",
              [[(12.0, 0.35), (-1.0, 0.35)], [(12.0, 2.5), (-1.0, 2.5)]], [2.05, 3.0]),
        piece("Rampa dall'approdo del Borgo alla via: l'uscita verso le case.",
              [[(-1.0, 2.5), (-1.0, 4.5), (-1.0, 8.0)], [(1.2, 2.5), (1.2, 4.5), (1.2, 8.0)]],
              [3.0, 3.0, 3.5], [2.84, 3.0, 3.5]),
    ]


def landing() -> list[dict]:
    """The landing of the footbridge on the bank of the Borgo, round the foot of the ramp, and the jetty beside it."""
    # It ends where the low quay begins, on the very same section: a finger of difference is a blade of earth.
    bank = Bank(*BORGO)
    water = [((-225.3, 365.8), 1.1), ((-223.5, 367.3), 1.1), ((-222.0, 368.6), 1.1), ((-221.2, 369.4), 1.1),
             ((-220.3, 370.6), 1.1), (bank.at(17.5, OVER_THE_WATER), 0.5)]
    inland = [(on_the_ramp(4.0, -1.8), 1.15), (on_the_ramp(4.0, 0.35), 1.15), (on_the_ramp(-1.0, 0.35), 1.15),
              (on_the_ramp(-1.0, 2.5), 1.15), ((-227.2, 379.5), 1.2), (bank.at(17.5, 9.5), 0.6)]
    jetty = [[(-231.6, 361.3), (-225.3, 365.8)], [(-232.9, 364.7), (-227.6, 368.3)]]
    place = lambda line: [geo(np.array(at)) for at in line]
    return [
        {"_cosa": "Approdo della passerella galleggiante, riva del Borgo.",
         "_nota": SOURCE + " Contorno dall'ortofoto a 20 cm (±0,3 m).",
         "linee": [{"punti": place([at for at, _ in line]), "quote": [height for _, height in line]} for line in (water, inland)],
         "di": [STONES], "muro": WALL_BORGO},
        {"_cosa": "Moletto accanto all'approdo, riva del Borgo.",
         "_nota": "Contorno dall'ortofoto a 20 cm (±0,3 m). STIMA: la quota (il laser non lo vede).",
         "linee": [{"punti": place(line), "quote": [0.5, 0.5]} for line in jetty], "di": [STONES], "muro": WALL_BORGO},
    ]


def crossing() -> list[dict]:
    """The floating footbridge."""
    start, end = np.array((-197.5, 338.4)), np.array((-223.9, 370.6))
    length = float(np.hypot(*(end - start)))
    at = lambda along: tuple(start + (end - start) * along / length)
    bridge = strip(
        "Passerella galleggiante fra la città e il Borgo San Giuliano",
        "Linea di OpenStreetMap, larga 2,3 m come nel Database Topografico della Regione (CC BY 4.0); a filo d'acqua, mezzo metro sul "
        "mare in mezzo e 1,1 ai due approdi (laser 2023-24 della Regione, rive.json.gz). Galleggia: non ha muri suoi.",
        [at(-0.4), at(3.0), at(6.0), at(length - 6.0), at(length - 3.0), at(length + 0.4)],
        [1.1, 1.1, 0.55, 0.55, 1.1, 1.1], 2.5, "assito", "concrete", galleggia=True)
    return [bridge]


# Le alzate di corten dei prati attorno al bacino: il filo sull'ortofoto a 20 cm (±0,3 m), dietro le panche, percorso col monte
# a sinistra. Quote e altezze le dice il laser, che rispetto all'ortofoto è spostato fino a 0,9 m: il salto si cerca lì attorno.
RISERS = {
    "borgo, fila di mezzo a ponente": [(-444.7, 323.9), (-424.2, 330.5)],
    "borgo, fila di mezzo": [(-423.7, 336.2), (-410.4, 344.8)],
    "borgo, fila alta": [(-448.0, 333.5), (-427.2, 338.2)],
    "borgo, fila alta verso la piazza": [(-412.3, 352.2), (-404.2, 358.5)],
    "borgo, fila alta a ponente": [(-458.0, 325.5), (-448.4, 328.5)],
    "borgo, fila bassa a ponente": [(-449.8, 313.5), (-443.1, 318.3)],
    "borgo, fila bassa verso la piazza": [(-405.7, 344.7), (-398.2, 352.2)],
    "città, a ponente": [(-351.33, 233.11), (-365.93, 229.51)],
    "città, in mezzo": [(-329.93, 239.51), (-334.93, 238.21), (-345.92, 235.51), (-348.88, 234.23)],
    "città, a levante": [(-306.64, 253.34), (-316.15, 247.74), (-319.84, 245.54), (-324.84, 242.25), (-327.34, 240.74)],
}
# Quanto è larga la fascia in piano ai piedi, e in quanti metri il suolo torna quello del prato, davanti e dietro.
STRIP, BEFORE, BEHIND = 2.0, 1.0, 1.8
# Alte tutte uguali: il salto che il laser vede, smussato, è fra 0,32 e 0,59 m, in mezzo 0,48; le panche davanti arrivano al ciglio.
RISE = 0.48


def terraces(ground: Ground) -> list[dict]:
    """The risers of the lawns round the basin, each with its level strip."""
    found = []
    for name, line in RISERS.items():
        places = [np.array(line[0])]
        for from_, to in zip(line, line[1:]):
            from_, to = np.array(from_), np.array(to)
            pieces = max(1, round(float(np.hypot(*(to - from_))) / 4.0))
            places += [from_ + (to - from_) * step / pieces for step in range(1, pieces + 1)]
        # The heights across each station, from downhill to uphill, a little inside the two ends.
        across = np.arange(-2.5, 2.51, 0.25)
        profiles = []
        for index, place in enumerate(places):
            here, there = places[max(index - 1, 0)], places[min(index + 1, len(places) - 1)]
            along = (there - here) / np.hypot(*(there - here))
            uphill = np.array((-along[1], along[0]))
            inwards = along * (0.8 if index == 0 else -0.8 if index == len(places) - 1 else 0.0)
            at = place + inwards + np.multiply.outer((-0.6, 0.0, 0.6), along)[:, None] + np.multiply.outer(across, uphill)
            profiles.append(np.nanmedian(ground.at(at), axis=0))
        # Where the step is for the laser: the half metre that rises most, less than a metre and a quarter away.
        middle = np.nanmedian(profiles, axis=0)
        climbs = [(middle[index + 2] - middle[index], across[index + 1]) for index in range(len(across) - 2) if abs(across[index + 1]) <= 1.25]
        step = max(climbs)[1]
        # The strip is level from end to end.
        height = lambda away: float(np.nanmedian(np.array(profiles)[:, np.abs(across - step - away) < 0.01]))
        foot = float(np.median([height(-away) for away in (1.0, 1.25, 1.5)]))
        if "--stampa" in sys.argv:
            print(f"{name}: piede {foot:.2f}, salto {height(0.5) - foot:.2f} a {step:+.2f} m dal filo")
        found.append({
            "_cosa": f"Alzata di corten e fascia in piano nel prato attorno al bacino: {name}.",
            "_nota": "Filo dall'ortofoto della Regione a 20 cm (±0,3 m); quote dal laser 2023-24 (rive.json.gz, ±0,05 m), che vede il salto: 0,48 m, la mediana. "
                     "Corten, giunti e lucette visti su immagini del Comune di Rimini mandate dall'autore (31/12/2026). STIMA: in quanti metri "
                     "il suolo torna quello del prato.",
            "alzata": [geo(place) for place in places], "quote": [round(foot, 2)] * len(places), "alta": RISE,
            "fascia": STRIP, "raccordi": [BEFORE, BEHIND], "muro": "corten"})
    return found


# Le piattaforme quadrate di ghiaietto, larghe 2 m, dove una scala incontra una fascia: la linea di mezzo di ciascuna.
LANDINGS = {
    "borgo 1": [(-449.5, 330.8), (-448.8, 332.7)],
    "borgo 2": [(-447.5, 326.3), (-446.8, 328.2)],
    "borgo 3": [(-445.1, 321.7), (-444.2, 323.5)],
    "borgo 4": [(-442.0, 317.1), (-440.8, 318.7)],
    "borgo 5": [(-426.2, 336.2), (-425.6, 338.2)],
    "borgo 6": [(-424.5, 333.2), (-423.5, 335.0)],
    "borgo 7": [(-423.2, 328.4), (-422.8, 330.4)],
    "borgo 8": [(-413.5, 349.2), (-412.3, 350.8)],
    "borgo 9": [(-409.4, 344.6), (-408.0, 346.0)],
    "borgo 10": [(-406.3, 341.8), (-404.9, 343.2)],
    "città 1": [(-350.3, 233.6), (-349.9, 235.6)],
    "città 2": [(-328.9, 239.8), (-328.5, 241.7)],
    "città 3": [(-367.9, 228.3), (-367.3, 230.2)],
    "città 4": [(-306.1, 254.8), (-304.9, 256.4)],
    "città 5": [(-305.8, 249.3), (-305.6, 251.3)],
    "città 6": [(-306.5, 244.8), (-306.3, 246.7)],
}
WASHED_GRAVEL = "cemento #d0bb97"


def landings(ground: Ground, steps: list[dict]) -> list[dict]:
    """The small level places of washed gravel between the stairs of the lawns: as high as the strip they touch."""
    found = []
    for name, (from_, to) in LANDINGS.items():
        from_, to = np.array(from_), np.array(to)
        along = (to - from_) / np.hypot(*(to - from_))
        uphill = np.array((-along[1], along[0]))
        inside = np.arange(-0.75, 0.76, 0.5)
        middle = (from_ + to) / 2 + np.multiply.outer(inside, along)[:, None] + np.multiply.outer(inside, uphill)
        height = float(np.nanmedian(ground.at(middle)))
        feet = [one["quote"][0] for one in steps if abs(one["quote"][0] - height) < 0.1
                and min(np.hypot(*(np.array(plan(*at)) - (from_ + to) / 2)) for at in one["alzata"]) < 2.6]
        height = round(feet[0] if feet else height, 2)
        line = lambda aside: {"punti": [geo(at + uphill * aside) for at in (from_, to)], "quote": [height] * 2}
        found.append({
            "_cosa": f"Piattaforma di ghiaietto chiaro nel prato attorno al bacino: {name}.",
            "_nota": "Posto e misura (2 x 2 m) dall'ortofoto della Regione a 20 cm (±0,3 m); in piano, alla quota della fascia accanto: laser 2023-24 "
                     "(rive.json.gz). Ghiaietto lavato visto su immagini del Comune di Rimini mandate dall'autore (31/12/2026).",
            "linee": [line(-1.0), line(1.0)], "di": [WASHED_GRAVEL], "muro": "corten"})
    return found


# Le scale fra una piattaforma e l'altra, o fra una piattaforma e il prato, hanno il loro suolo, una salita sola: il reticolo
# del prato (10 m) sbaglia fino a mezzo metro, e dalla piattaforma si saliva di 40-75 cm in un colpo. Una scala è di una
# piattaforma se il suo capo le sta a meno di così.
AT_A_LANDING = 1.7


def dug_stairs(corrections: dict, level: list[dict]) -> list[dict]:
    """The ground under the stairs that touch a landing: one slope from it to the other landing or to the lawn, as wide as they are."""
    middles = [(np.mean([plan(*at) for line in one["linee"] for at in line["punti"]], axis=0), one["linee"][0]["quote"][0]) for one in level]
    found = []
    stairs = {name: known for name, known in corrections.items() if isinstance(known, dict) and known.get("surface") == "metal_grid"}
    for name, stair in stairs.items():
        if stair.get("highway") != "steps":
            continue
        ends = [np.array(plan(*at)) for at in (stair["punti"][0], stair["punti"][-1])]
        near = [min((float(np.hypot(*(middle - at))), height) for middle, height in middles) for at in ends]
        # How high the landing at each end is, if there is one: the lower one is the foot, a stair with one alone climbs from it.
        heights = [height if away < AT_A_LANDING else None for away, height in near]
        if heights == [None, None]:
            continue
        if heights[0] is None or (heights[1] is not None and heights[1] < heights[0]):
            ends, heights = ends[::-1], heights[::-1]
        up = (ends[1] - ends[0]) / np.hypot(*(ends[1] - ends[0]))
        aside = np.array((up[1], -up[0])) * stair["width"] / 2
        across = lambda at: [geo(at - aside), geo(at + aside)]
        line = lambda at, height: {"punti": across(at), "quote": [height] * 2}
        one = {
            "_cosa": f"Il suolo sotto la scala {name}: una salita sola fra la piattaforma e l'altro capo.",
            "_nota": "Scala di gradini pieni di corten che parte dalla piattaforma, coi fianchi di corten contro il prato: immagini del Comune di "
                     "Rimini mandate dall'autore (31/12/2026). Capi e larghezza sono quelli della scala; quote quelle delle piattaforme. "
                     "STIMA: salita uguale da capo a capo.",
            # A little way under the landing: between the two no blade of the lawn is left standing.
            "linee": [line(ends[0] - up * 0.3, heights[0]), line(ends[0] + up * 0.05, heights[0])], "di": ["prato", "prato"], "muro": "corten"}
        if heights[1] is None:
            # To the lawn, up or down, as high as the lawn is there.
            one["ciglio"] = across(ends[1])
        else:
            one["linee"] += [line(ends[1], heights[1]), line(ends[1] + up * 0.3, heights[1])]
            one["di"].append("prato")
        if "--stampa" in sys.argv:
            print(f"{name}: da {heights[0]} a {heights[1] or 'il prato'} in {np.hypot(*(ends[1] - ends[0])):.1f} m, {stair['step_count']} gradini")
        found.append(one)
    return found


BRICKS = "mattoni #a9683f"
WALL_SQUARE = "brick #a5714c"
# Il filo fra i mattoni e il primo gradone, da ponente a levante, e il verso in cui i gradoni scendono nell'acqua.
STEPS, INTO_THE_WATER = [(-387.15, 352.3), (-379.55, 358.3)], np.array((0.62, -0.785))


def square() -> list[dict]:
    """The brick court of piazza sull'Acqua, its steps into the water, the foot of the stair that comes down to it, and the lawn around."""
    place = lambda line: [geo(np.array(at)) for at in line]
    level = lambda line, height: {"punti": place(line), "quote": [height] * len(line)}
    seen = ("Contorno dall'ortofoto a 20 cm (±0,3 m); quota del piazzale dal laser 2023-24 della Regione (rive.json.gz): 0,6 m sul mare, piatto "
            "entro 5 cm. Mattoni rossi a file parallele alla gradonata: ortofoto e immagini del Comune di Rimini mandate dall'autore (31/12/2026). ")
    shore = [(-398.4, 357.0), (-391.0, 351.5), *STEPS]
    wall = [(-398.4, 366.4), (-392.0, 365.6), (-386.0, 364.9), (-378.2, 364.0)]
    made = [
        {"_cosa": "Piazzale di mattoni di piazza sull'Acqua.",
         "_nota": seen + "STIMA: il filo del muro dipinto dietro (±0,5 m, sotto i pini).",
         "linee": [level(shore, 0.6), level(wall, 0.6)], "di": [BRICKS], "verso": 141.7, "muro": "plaster #ece6da"},
        {"_cosa": "Piazza sull'Acqua, sotto la gradonata.", "_nota": seen,
         "linee": [level([STEPS[1], (-373.9, 350.4), (-366.0, 356.6)], 0.6), level([(-378.2, 364.0), (-375.3, 366.1), (-371.3, 362.0)], 0.6)],
         "di": [BRICKS], "verso": 141.7, "muro": WALL_SQUARE},
    ]
    made.append(upstairs())
    # Pietra e mattone consumati, sempre più verdi d'alghe verso l'acqua: colori letti sulle stesse immagini.
    for index, (height, tone) in enumerate(((0.42, "#94714f"), (0.24, "#7f7046"), (0.06, "#666a3e"))):
        lines = [[tuple(np.array(at) + INTO_THE_WATER * 0.6 * (index + out)) for at in STEPS] for out in (1, 0)]
        made.append({
            "_cosa": f"Gradone {index + 1} di piazza sull'Acqua, verso l'acqua.",
            "_nota": "Tre gradoni che scendono nell'acqua: immagini del Comune di Rimini mandate dall'autore (31/12/2026); fascia larga 1,8 m "
                     "sull'ortofoto a 20 cm. STIMA: alzate di 18 cm.",
            "linee": [level(line, height) for line in lines], "di": [f"mattoni {tone}"], "verso": 51.7, "muro": WALL_SQUARE})
    return made + lawn()


def upstairs() -> dict:
    """The ground above the painted wall: level up to the wall. The survey, whose points thin out under the pines, comes down with the lawn."""
    behind = [(-404.6, 368.0), (-398.45, 367.3), (-392.05, 366.5), (-386.05, 365.8), (-378.6, 364.95)]
    level = [3.98, 4.02, 4.08, 4.12, 4.2]
    line = lambda back: [geo(np.array((east + 0.12 * back, north + back))) for east, north in behind]
    return {
        "_cosa": "Il marciapiede sopra il muro dipinto di piazza sull'Acqua.",
        "_nota": "Laser 2023-24 della Regione (rive.json.gz): 4,1-4,2 m a cinque metri dal muro; più vicino, sotto i pini, i suoi punti scendono col prato "
                 "di sotto, dove il muro c'è. STIMA: in piano fino al muro (±0,15 m); marciapiede largo 4,4 m, fin dove l'ortofoto mostra il muso delle auto in sosta: ci stanno i pini.",
        "linee": [{"punti": line(0.0), "quote": level}, {"punti": line(4.4), "quote": [at + 0.02 for at in level]}],
        "ciglio": line(6.2), "di": ["cemento #bdb8ac", "asfalto"], "muro": "plaster #ece6da"}


def lawn() -> list[dict]:
    """The boardwalk along the water, and the grass that comes down to it and to the court: slopes, not walls."""
    place = lambda line: [geo(np.array(at)) for at in line]
    level = lambda line: {"punti": place(line), "quote": [0.6] * len(line)}
    note = ("Dal laser 2023-24 della Regione (rive.json.gz): l'assito è in piano a 0,6 m; il prato sale a 1,5-2,5 m in 4-5 m, senza muri. "
            "Contorni dall'ortofoto a 20 cm (±0,3 m).")
    return [
        {"_cosa": "L'assito lungo la riva fino all'angolo di piazza sull'Acqua, e il prato che gli scende addosso.", "_nota": note,
         "linee": [level([(-401.9, 335.3), (-394.1, 341.4), (-385.2, 348.5), (-386.03, 350.89), (-387.15, 352.3)]),
                   level([(-402.0, 335.43), (-394.2, 341.53), (-385.4, 348.55), (-386.2, 350.85), (-387.4, 352.25)]),
                   level([(-403.8, 337.8), (-396.0, 343.9), (-389.0, 349.4), (-389.8, 350.24), (-391.0, 351.5)])],
         "ciglio": place([(-405.6, 340.2), (-398.5, 346.8), (-393.5, 350.6), (-393.55, 350.75), (-393.6, 350.9)]), "di": [EDGE, BOARDS, "prato"], "muro": "concrete #cdbfa6"},
        {"_cosa": "Il prato che scende al piazzale di mattoni di piazza sull'Acqua.", "_nota": note,
         "linee": [level([(-390.9, 351.6), (-394.6, 354.3), (-398.3, 357.1), (-398.3, 361.0), (-398.3, 366.5)]),
                   level([(-391.0, 351.5), (-394.7, 354.2), (-398.45, 357.0), (-398.45, 361.0), (-398.45, 366.52)])],
         "ciglio": place([(-393.6, 350.9), (-396.3, 352.6), (-401.0, 354.9), (-402.4, 359.5), (-402.4, 366.98)]),
         "di": [BRICKS, "prato"], "muro": "plaster #ece6da"},
    ]


BOARDS = "assito #a08672"
# Il cordolo chiaro fra le tavole e l'acqua.
EDGE = "cemento #d6c9b2"


def main() -> None:
    ground = Ground()
    banks = city(ground) + ramp() + landing() + borgo(ground)
    if "--stampa" in sys.argv:
        for bank, start, end in ((Bank(*CITY), 18, 178), (Bank(*BORGO), 22, 208)):
            for one in sections(ground, bank, start, end):
                print("  ".join(f"{key} {value:.2f}" for key, value in one.items()))
        dug_stairs(json.loads(CORRECTIONS.read_text(encoding="utf-8")), landings(ground, terraces(ground)))
        return
    corrections = json.loads(CORRECTIONS.read_text(encoding="utf-8"))
    # L'approdo prima della passerella che ci arriva: dove si sovrappongono conta il primo.
    corrections[WATER]["banchine"] = banks + crossing() + square()
    corrections[WATER]["terrazze"] = terraces(ground)
    level = landings(ground, corrections[WATER]["terrazze"])
    corrections[WATER]["piazzole"] = level + dug_stairs(corrections, level)
    CORRECTIONS.write_text(json.dumps(corrections, ensure_ascii=False, indent=2, allow_nan=False) + "\n", encoding="utf-8")
    print(f"{len(corrections[WATER]['banchine'])} banchine, {len(corrections[WATER]['terrazze'])} terrazze e {len(corrections[WATER]['piazzole'])} piazzole in {CORRECTIONS.name}")


if __name__ == "__main__":
    main()
