#!/usr/bin/env python3
"""Le banchine basse del porto canale, ricavate dalle quote del laser della Regione.

`data/regione/rive.json.gz` dice quanto è alto il suolo ogni mezzo metro lungo l'acqua (DTM 0,5 m RER 2023-24,
CC BY 4.0). Qui se ne leggono le sezioni di traverso alla riva, una ogni quattro metri: a che quota sta la
banchina, dove finisce contro il muro (a mezza altezza del salto), dove invece dietro c'è un pendio (dal piede
al ciglio). Ne esce la lista `banchine` sotto `way/113883622` in `data/osm/correzioni.json`, che il gioco legge
(`crates/osm/src/quays.rs`; che cosa vuol dire ogni parola è in `docs/DATI.md`).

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


def square() -> list[dict]:
    """The brick court of piazza sull'Acqua, and under the stair that comes down to it."""
    shore = [(-398.4, 357.0), (-391.0, 351.5), (-386.0, 350.0), (-378.4, 357.0), (-373.9, 350.4), (-366.0, 356.6)]
    wall = [(-398.4, 368.2), (-388.0, 367.4), (-381.0, 366.6), (-379.5, 366.4), (-375.3, 366.1), (-371.3, 362.0)]
    lines = [{"punti": [geo(np.array(place)) for place in line], "quote": [0.6] * len(line)} for line in (shore, wall)]
    return [{
        "_cosa": "Piazzale di mattoni di piazza sull'Acqua, col piede della gradonata.",
        "_nota": "Quota del piazzale dal laser 2023-24 della Regione (rive.json.gz): 0,6 m sul mare, piatto entro 5 cm. Contorno dall'ortofoto "
                 "a 20 cm (±0,3 m). Mattoni visti nelle fotografie dell'autore. STIMA: il filo del muro dietro (±1 m, sotto i pini) e la fascia "
                 "fra il piazzale e il muro, che dal vero è un'aiuola alta 0,8-1,6 m.",
        "linee": lines, "di": ["selciato #b98c6e"], "muro": "brick #b98c6e"}, lawn()]


def lawn() -> dict:
    """The boardwalk along the water, and the grass that comes down to it and to the court: slopes, not walls."""
    within = [(-401.9, 335.3), (-394.1, 341.4), (-385.0, 348.6), (-386.5, 351.2), (-397.6, 357.4), (-397.6, 367.6)]
    edge = [(-403.8, 337.8), (-396.0, 343.9), (-389.3, 349.3), (-391.0, 351.5), (-398.4, 357.0), (-398.4, 367.6)]
    brink = [(-406.5, 341.2), (-399.5, 348.0), (-399.0, 351.0), (-400.5, 352.5), (-403.0, 354.8), (-403.5, 367.0)]
    place = lambda line: [geo(np.array(at)) for at in line]
    return {
        "_cosa": "L'assito lungo la riva e il prato che scende a lui e al piazzale di mattoni di piazza sull'Acqua.",
        "_nota": "Dal laser 2023-24 della Regione (rive.json.gz): l'assito è in piano a 0,6 m; il prato sale a 1,5-2,5 m in 4-5 m, senza muri. "
                 "Contorni dall'ortofoto a 20 cm (±0,3 m).",
        "linee": [{"punti": place(line), "quote": [0.6] * len(line)} for line in (within, edge)],
        "ciglio": place(brink), "di": ["assito #7d5938", "prato"], "muro": "brick #b98c6e"}


def main() -> None:
    ground = Ground()
    banks = city(ground) + ramp() + landing() + borgo(ground)
    if "--stampa" in sys.argv:
        for bank, start, end in ((Bank(*CITY), 18, 178), (Bank(*BORGO), 22, 208)):
            for one in sections(ground, bank, start, end):
                print("  ".join(f"{key} {value:.2f}" for key, value in one.items()))
        return
    corrections = json.loads(CORRECTIONS.read_text(encoding="utf-8"))
    # L'approdo prima della passerella che ci arriva: dove si sovrappongono conta il primo.
    corrections[WATER]["banchine"] = banks + crossing() + square()
    CORRECTIONS.write_text(json.dumps(corrections, ensure_ascii=False, indent=2, allow_nan=False) + "\n", encoding="utf-8")
    print(f"{len(corrections[WATER]['banchine'])} banchine in {CORRECTIONS.name}")


if __name__ == "__main__":
    main()
