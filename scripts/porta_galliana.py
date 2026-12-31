#!/usr/bin/env python3
"""Porta Galliana and the hollow it stands in, written into data/osm/correzioni.json.

Every number here is read on the picture from the air of the Region (20 cm), on its survey of the ground of
2023-24 (half a metre, taken after the excavation) and on a photograph of the author whose camera was worked out
from them; what comes from elsewhere is said to be an estimate. The sheet with the sources and the errors of each
is kept beside the work (see docs/CREDITI.md and docs/DATI.md, "Porta Galliana").

Two frames:
* the gate: `u` along its wall towards the port (bearing 310.15), `v` out of its front (north-east), `z` up from
  the platform of washed gravel, which is 0.75 m above the sea;
* the port: `x` along the wall on the port (bearing 44, north-east), `d` from its face towards the street.

    python3 scripts/porta_galliana.py            # rewrites the entries of the gate, leaves everything else
"""

import gzip
import json
import math
from pathlib import Path

import numpy as np

ROOT = Path(__file__).resolve().parent.parent
FILE = ROOT / "data/osm/correzioni.json"
ORIGIN = (44.0607998, 12.5676146)
EAST = 111320 * math.cos(math.radians(ORIGIN[0]))
NORTH = 110950.0
GATE = "way/1105722017"
PLATFORM = 0.75

RUST = "#7f5440"
ROSY = "#dcc4b5"
GRAVEL = "#cdbfa6"
MORTAR = "#d6c9b0"
RIMMED = "#b9a08a"
SOURCES = ("Fonti: fotografia dell'autore (macchina ricostruita), ortofoto a 20 cm e laser del suolo 2023-24 a 0,5 m della "
           "Regione Emilia-Romagna (CC BY 4.0). ")


def bearing(degrees: float) -> np.ndarray:
    return np.array([math.sin(math.radians(degrees)), math.cos(math.radians(degrees))])


ALONG, OUT = bearing(310.15), bearing(40.15)
FOOT = np.array([-46.2, 438.62]) - 0.046 * OUT
PORT, STREET = bearing(44.0), bearing(134.0)
CORNER = np.array([-45.807, 444.901])
# The platform between the two halves of the basin: its long sides, its two corners towards the gate (on the street,
# on the port), how much lower than the washed gravel its rim of old bricks is (the photograph of the author, taken
# from 0.6 m over it, and the one from above of the town disagree by just that), how wide the rim is on the street,
# on the port and towards the gate; along the wall on the port, where the basin ends and where the drain is.
LONG = bearing(41.5)
SUNK, RIM = 0.045, (0.65, 0.53, 0.45)
BASIN_END, DRAIN = 7.42, 8.34


def geo(place) -> list[float]:
    return [round(ORIGIN[0] + float(place[1]) / NORTH, 7), round(ORIGIN[1] + float(place[0]) / EAST, 7)]


def gate(u: float, v: float) -> np.ndarray:
    return FOOT + ALONG * u + OUT * v


def port(x: float, d: float) -> np.ndarray:
    return CORNER + PORT * x + STREET * d


def platform(aside: float, ahead: float | None = None, x: float | None = None) -> np.ndarray:
    """A place of the platform: `aside` from its side on the street, `ahead` of the end towards the gate, or where it
    meets the line at `x` along the port."""
    street_side, port_side = gate(-3.58, 8.36), gate(0.42, 8.32)
    start = street_side + (port_side - street_side) * aside / 4.0
    if ahead is None:
        ahead = (x - float((start - CORNER) @ PORT)) / float(LONG @ PORT)
    return start + LONG * ahead


class Ground:
    """The survey of the ground of 2023-24, half a metre."""

    def __init__(self) -> None:
        with gzip.open(ROOT / "data/regione/rive.json.gz") as file:
            survey = json.load(file)
        self.wide, self.high = survey["colonne"], survey["righe"]
        heights = [math.nan if one is None else one / 100 for one in survey["quote_cm"]]
        self.heights = np.array(heights, float).reshape(self.high, self.wide)
        self.west = (survey["ovest"] - ORIGIN[1]) * EAST
        self.north = (survey["nord"] - ORIGIN[0]) * NORTH
        self.step = ((survey["est"] - survey["ovest"]) * EAST / self.wide, (survey["nord"] - survey["sud"]) * NORTH / self.high)

    def at(self, place, around: float = 0.5) -> float:
        """The middle height around a place."""
        read = []
        for east in (-around, 0.0, around):
            for north in (-around, 0.0, around):
                column = int((place[0] + east - self.west) / self.step[0])
                row = int((self.north - place[1] - north) / self.step[1])
                read.append(self.heights[row, column])
        return round(float(np.nanmedian(read)), 2)


# ---------------------------------------------------------------- the ground

# The top of the wall that holds the street, on the picture from the air, which leans what is 3 m higher by 0.28 m to
# the north-west: moved back by as much. The survey of the ground agrees within 0.3 m.
STREET_WALL = [(east + 0.28 * 0.7193, north - 0.28 * 0.6947) for east, north in [(-64.6, 422.9), (-60.0, 425.3), (-55.5, 427.4), (-52.5, 428.6), (-49.0, 429.7), (-45.2, 430.4), (-44.2, 432.2),
               (-42.0, 434.2), (-39.6, 436.2), (-37.2, 438.6), (-35.6, 441.0), (-34.9, 443.3), (-34.0, 445.3), (-31.8, 447.4),
               (-29.6, 449.8), (-27.4, 451.9), (-25.2, 454.0), (-23.2, 456.4), (-21.3, 458.2), (-19.3, 460.3), (-17.4, 462.6),
               (-15.4, 464.9), (-14.0, 466.9)]]


def street_wall(x: float) -> np.ndarray:
    """The foot of the wall of the street where a line across the hollow meets it."""
    places = [np.array(place) for place in STREET_WALL]
    told = [(float((place - CORNER) @ PORT), float((place - CORNER) @ STREET)) for place in places]
    return port(x, float(np.interp(x, [one[0] for one in told], [one[1] for one in told])))


def beside_the_street(by: float) -> list[np.ndarray]:
    """The line of the wall of the street moved so far into the street, square to it at every turn."""
    places = [np.array(place) for place in STREET_WALL]
    ways = [(b - a) / np.linalg.norm(b - a) for a, b in zip(places, places[1:])]
    moved = []
    for index, place in enumerate(places):
        one, other = ways[max(index - 1, 0)], ways[min(index, len(ways) - 1)]
        out = np.array([one[1] + other[1], -one[0] - other[0]])
        out /= np.linalg.norm(out)
        moved.append(place + out * by / float(out @ np.array([one[1], -one[0]])))
    return moved


def cycleway() -> list[list[float]]:
    """The line of the path along the railing, whose map lets it into the hollow at two bends: moved back over the street,
    as far from the railing as the middle of the path is on the picture from the air."""
    with gzip.open(ROOT / "data/osm/centro-storico.osm.json.gz") as file:
        ways = json.load(file)["elements"]
    way = next(one for one in ways if one["type"] == "way" and one["id"] == 846773057)
    rail = beside_the_street(0.2)
    moved = []
    for node in way["geometry"]:
        place = np.array([(node["lon"] - ORIGIN[1]) * EAST, (node["lat"] - ORIGIN[0]) * NORTH])
        near = None
        for a, b in zip(rail, rail[1:]):
            ahead = (b - a) / np.linalg.norm(b - a)
            along = float(np.clip((place - a) @ ahead, 0, np.linalg.norm(b - a)))
            out = np.array([ahead[1], -ahead[0]])
            off = place - (a + ahead * along)
            if near is None or np.linalg.norm(off) < near[0]:
                near = (float(np.linalg.norm(off)), a + ahead * along, out, float(off @ out))
        far, foot, out, side = near
        # Only the nodes beside the railing: the ends of the way go on elsewhere.
        if far < 1.4 or (side < 0 and far < 4.0):
            place = foot + out * 1.6
            moved.append(geo(place))
        else:
            moved.append([node["lat"], node["lon"]])
    return moved


def street_end(v: float) -> np.ndarray:
    """Where a line across the hollow, so far out of the gate, meets the wall of the street."""
    places = [np.array(place) for place in STREET_WALL]
    told = [(float((place - FOOT) @ OUT), float((place - FOOT) @ ALONG)) for place in places]
    for (v0, u0), (v1, u1) in zip(told, told[1:]):
        if u0 < 0 and min(v0, v1) <= v <= max(v0, v1):
            return gate(u0 + (u1 - u0) * (v - v0) / (v1 - v0), v)
    raise ValueError(v)


def line(places, heights) -> dict:
    return {"punti": [geo(place) for place in places], "quote": [round(float(height), 2) for height in heights]}


def quay(what: str, note: str, lines: list[dict], strips: list[str], wall: str) -> dict:
    return {"_cosa": what, "_nota": SOURCES + note, "linee": lines, "di": strips, "muro": wall}


# The steps of corten: six flights of three risers, a landing every 2.45 m; the heights of the landings are those of
# the survey (within 5 cm), how many risers there are between two of them is an estimate.
FLIGHTS, FIRST, EVERY, TREAD = 6, -17.1, 2.45, 0.45
RISE = (3.65 - PLATFORM) / (FLIGHTS * 3)
# The edge of the stair towards the port, and how wide it is.
STAIR = ((-17.0, -1.55), (-30.3, -2.6), 1.95)


def stair_edge(x: float) -> float:
    (a, da), (b, db), _ = STAIR
    return da + (db - da) * (x - a) / (b - a)


def ground_of_the_hollow(ground: Ground) -> list[dict]:
    wall = f"plaster {ROSY}"
    # Under the wall on the port, so that no crack is left between the hollow and the bank outside.
    under = lambda x: port(x, stair_edge(x) - 0.4) if x <= -16 else port(x, -0.4 - 0.09 * max(-6 - x, 0))
    made = []
    # The steps: level under each flight, up behind its last riser, level along the landing.
    stations = [(-16.6, PLATFORM)]
    for flight in range(FLIGHTS):
        foot, low = FIRST - EVERY * flight, PLATFORM + RISE * 3 * flight
        stations += [(foot, low), (foot - 2 * TREAD - 0.03, low), (foot - 3 * TREAD, low + RISE * 3)]
    stations.append((-31.2, 3.65))
    xs, zs = [one[0] for one in stations], [one[1] for one in stations]
    wide = STAIR[2]
    made.append(quay(
        "Porta Galliana: ciò che sta sotto la scala di gradoni di corten, fra il prato e il muro sul porto.",
        "Misurati posto, larghezza (1,9 m) e quote dei pianerottoli (± 5 cm).",
        [line([under(x) for x in xs], zs), line([port(x, stair_edge(x)) for x in xs], zs),
         line([port(x, stair_edge(x) + wide) for x in xs], zs)],
        ["cemento #8d6a58", "cemento #8a5f4b"], f"plaster {RUST}"))
    # The lawn beside it, in two slopes with a low step between them.
    lawn = [(-16.95, 1.2), (-19.0, 1.62), (-21.8, 2.24), (-23.6, 2.34), (-23.95, 2.76), (-26.0, 3.08), (-28.0, 3.46), (-28.9, 3.6)]
    xs, zs = [one[0] for one in lawn], [one[1] for one in lawn]
    made.append(quay(
        "Porta Galliana: il prato a due balze accanto alla scala di gradoni.",
        "Quote misurate sul laser lungo la mezzeria (± 0,1 m); il salto fra le due balze è fra 0,35 e 0,45 m.",
        [line([port(x, stair_edge(x) + wide) for x in xs], zs), line([street_wall(x) for x in xs], zs)], ["prato"], wall))
    # Two low platforms of washed gravel at the foot of the lawn and of the steps, one on the other.
    for high, near, far in (
        (0.65, [(-57.1, 435.4), (-54.4, 433.0), (-53.0, 434.3), (-50.6, 431.9)], [(-58.9, 434.1), (-56.6, 431.7), (-55.0, 430.4), (-52.4, 429.0)]),
        (PLATFORM, [(-57.4, 435.1), (-54.4, 432.4), (-53.1, 433.7), (-51.1, 431.7)], [(-58.9, 434.1), (-56.6, 431.7), (-55.0, 430.4), (-52.6, 429.15)])):
        made.insert(0, quay(
            "Porta Galliana: una delle due pedane di ghiaietto lavato ai piedi della scala e del prato, col bordo di corten.",
            "Due gradini di 10 cm (laser); contorno dall'ortofoto (± 0,2 m).",
            [line(near, [high] * 4), line(far, [high] * 4)], [f"cemento {GRAVEL}"], f"plaster {RUST}"))
    # The pebbles, before and behind the gate, from the steps to the two stumps.
    # A station at every turn of the wall of the street: between two of them the edge is straight.
    turns = [float((np.array(place) - CORNER) @ PORT) for place in STREET_WALL]
    xs = sorted([-17.3, -5.1, -1.9, *(x for x in turns if -17.0 < x < -2.2 and abs(x + 5.1) > 0.4)])
    front = [under(x) for x in xs] + [gate(5.3, 4.9)]
    back = [street_wall(x) for x in xs] + [street_end(4.9)]
    made.append(quay(
        "Porta Galliana: l'acciottolato davanti e dietro l'arco, a tre metri sotto via Bastioni Settentrionali.",
        "Quota 0,55 m sul mare (laser, ± 5 cm).",
        [line(front, [0.55] * len(front)), line(back, [0.55] * len(back))], [f"acciottolato {MORTAR}"], wall))
    # The platform between the two halves of the basin, then its rim, then what goes on to the drain, then the basin
    # itself, which goes under it. Of two pieces that overlap the first is the one that is there.
    gravel = [platform(4.0 - RIM[1], RIM[2]), platform(4.0 - RIM[1], x=DRAIN - 0.08)], [platform(RIM[0], RIM[2]), platform(RIM[0], x=DRAIN - 0.08)]
    made.append(quay(
        "Porta Galliana: la piattaforma di ghiaietto lavato fra le due parti della vasca.",
        "Larga 4,0 m con la sua fascia (ortofoto e fotografia ricostruita, ± 0,1), 0,75 m sul mare (laser).",
        [line(gravel[0], [PLATFORM, PLATFORM + 0.01]), line(gravel[1], [PLATFORM, PLATFORM + 0.01])], [f"cemento {GRAVEL}"], f"concrete {RIMMED}"))
    rim = [platform(4.0, 0.0), platform(4.0, x=BASIN_END)], [platform(0.0, 0.0), platform(0.0, x=BASIN_END)]
    made.append(quay(
        "Porta Galliana: ciò che sta sotto la fascia di cotto attorno alla piattaforma.",
        "Larga 0,65 m verso la strada, 0,53 verso il porto, 0,45 in testa (due fotografie stese in pianta, ± 0,05), 4,5 cm sotto il ghiaietto (± 1 cm).",
        [line(rim[0], [PLATFORM - SUNK] * 2), line(rim[1], [PLATFORM - SUNK] * 2)], [f"cemento {RIMMED}"], f"concrete {RIMMED}"))
    made.append(quay(
        "Porta Galliana: ciò che sta sotto la fascia di cotto fra la vasca e la canaletta di scolo.",
        "Da 7,42 a 8,26 m lungo il muro sul porto (fotografia ricostruita, ± 0,05).",
        [line([port(x, -1.5) for x in (BASIN_END, DRAIN - 0.08)], [PLATFORM - 0.02] * 2),
         line([street_wall(x) for x in (BASIN_END, DRAIN - 0.08)], [PLATFORM - 0.02] * 2)], [f"cemento {RIMMED}"], wall))
    ledge = [gate(5.3, 4.9), port(3.5, -1.5), port(BASIN_END, -1.5)], [gate(3.32, 4.9), port(3.5, 0.42), port(BASIN_END, 0.42)]
    made.append(quay(
        "Porta Galliana: il cordolo di cemento fra la vasca e il muro sul porto.",
        "Largo 0,4 m, 0,2 m sotto la piattaforma (fotografia ricostruita, ± 5 cm).",
        [line(ledge[0], [0.55] * 3), line(ledge[1], [0.55] * 3)], ["cemento #a9ad95"], "plaster #8f977f"))
    basin = [gate(3.32, 4.9), port(3.5, 0.42), port(BASIN_END, 0.42)], [street_end(4.9), street_wall(4.3), street_wall(BASIN_END)]
    made.append(quay(
        "Porta Galliana: il fondo della vasca.",
        "Il contorno è misurato; la profondità, 0,35 m sotto il pelo dell'acqua, è una STIMA (dalle immagini si vede il fondo).",
        [line(basin[0], [0.1] * 3), line(basin[1], [0.1] * 3)], ["cemento #8d9a80"], wall))
    # From the drain to the lawn of the garden, all at one height.
    xs = [DRAIN - 0.08, 9.2, 11.5, 13.0]
    made.append(quay(
        "Porta Galliana: il piano di ghiaietto lavato fra la vasca e il giardino.", "Quota misurata (laser, ± 5 cm).",
        [line([port(x, -1.5) for x in xs], [0.76] * 4), line([street_wall(x) for x in xs], [0.76, 0.76, 0.78, 0.86])],
        [f"cemento {GRAVEL}"], wall))
    # The garden: the lawn along the port, the path along the street, both climbing towards the roundabout.
    xs = [13.0, 14.8, 17.8, 20.9, 24.0, 26.6, 29.5, 32.5, 34.6, 36.4]
    lawn = [0.86] + [ground.at(port(x, 2.0)) for x in xs[1:]]
    path = [0.86] + [ground.at(port(x, 6.0)) for x in xs[1:]]
    edge = [5.45, 5.35, 5.3, 5.25, 5.2, 5.1, 4.95, 4.75, 4.55, 4.4]
    made.append(quay(
        "Porta Galliana: il giardino fra la vasca e la rotonda, il prato lungo il muro sul porto e il vialetto lungo la strada.",
        "Quote misurate sul laser ogni tre metri (± 0,1); orlo fra prato e vialetto dall'ortofoto (± 0,2).",
        [line([port(x, -1.5) for x in xs], lawn), line([port(x, 0.1) for x in xs], lawn),
         line([port(x, d) for x, d in zip(xs, edge)], path), line([street_wall(x) for x in xs], path)],
        ["prato", "prato", f"cemento {GRAVEL}"], wall))
    # Its end, up to the pavement: the survey climbs 1.3 m in less than three.
    xs, top = [36.4, 36.75, 39.45, 40.2], ground.at(port(40.2, 5.0))
    made.append(quay(
        "Porta Galliana: il capo del giardino, che risale al marciapiede della rotonda.",
        "Il salto di 1,3 m in meno di tre è misurato (laser); che sul vialetto siano gradini è una STIMA. DA FOTOGRAFARE.",
        [line([port(x, 0.1) for x in xs], [lawn[-1], lawn[-1], top - 0.05, top]),
         line([port(x, 4.4) for x in xs], [path[-1], path[-1], top - 0.05, top]),
         line([port(x, 7.7) for x in xs], [path[-1], path[-1], path[-1], top])],
        ["prato", f"cemento {GRAVEL}"], wall))
    return made


def steps() -> list[dict]:
    made = []
    for flight in range(FLIGHTS):
        foot = FIRST - EVERY * flight
        near, far = port(foot, stair_edge(foot) + STAIR[2] - 0.02), port(foot, stair_edge(foot) + 0.02)
        # Left and right of who looks up it: up is south-west.
        made.append({"da": geo(near), "a": geo(far), "gradini": 3, "pedata": TREAD, "alzata": round(RISE, 3), "colore": RUST,
                     "di": "metallo"})
    made[0]["_nota"] = (SOURCES + "Sei rampe di gradoni di corten; quote dei pianerottoli misurate, alzate (16 cm, tre per rampa) e "
                        "pedate (45 cm) STIMA. DA CONTARE.")
    return made


def floors(ground: Ground) -> list[dict]:
    slab = lambda places: [geo(place) for place in places]
    made = []
    # The boards of the footbridge, then two low steps down to the pebbles.
    middle = lambda share, side: gate(-1.6 + 0.05 * share, 9.3 - 7.75 * share) + ALONG * side
    deck = lambda a, b, high, more: {"contorno": slab([middle(a, -0.72), middle(b, -0.72), middle(b, 0.72), middle(a, 0.72)]),
                                     "quota": round(high, 3), "colore": "#9a938b", "di": "legno", **more}
    note = "Passerella: 7,5 m, tavole di legno grigio fra due travi di corten (ortofoto e fotografia ricostruita, ± 0,1 m)."
    made += [deck(0.0, 0.55, 0.70, {"_nota": note, "sotto": 0.55}), deck(0.55, 0.86, 0.27, {}), deck(0.86, 1.0, 0.14, {})]
    # Its two beams of corten, a hand higher than the boards.
    for side in (-0.79, 0.79):
        strip = lambda a, b: slab([middle(a, side - 0.07), middle(b, side - 0.07), middle(b, side + 0.07), middle(a, side + 0.07)])
        made += [{"contorno": strip(0.0, 0.53), "quota": 0.86, "sotto": 0.5, "colore": RUST, "di": "metallo"},
                 {"contorno": strip(0.56, 1.0), "quota": 0.36, "colore": RUST, "di": "metallo"}]
    made += irons()
    return made


def irons() -> list[dict]:
    """What is of iron in the floor: the drain, the lids, the round caps in the rim of the platform."""
    slab = lambda places, high, colour, more: {"contorno": [geo(place) for place in places], "quota": high, "colore": colour, **more}
    iron = {"di": "metallo"}
    end = street_wall(DRAIN)
    far = float((end - CORNER) @ STREET)
    made = [slab([port(DRAIN - 0.075, 0.02), port(DRAIN - 0.075, far), port(DRAIN + 0.075, far), port(DRAIN + 0.075, 0.02)][::-1], 0.008, "#4a3932", {
        "_nota": "Canaletta di scolo con la griglia, da un muro all'altro; tappi di corten: posti dalle fotografie stese in pianta (± 0,1 m). Le due botole di ghiaietto col telaio sottile non ci sono.", **iron})]
    # Along the foot of the gate, under the arch; at the end of the two beams of the footbridge; the grate and the lids
    # among the pebbles (four pictures laid flat, within 0.3 m).
    made.append(slab([gate(-5.4, 0.06), gate(1.65, 0.06), gate(1.65, 0.19), gate(-5.4, 0.19)][::-1], 0.012, "#6b4636", iron))
    for side in (-1.05, 1.05):
        made.append(slab([gate(-1.6 + side + a, 9.02 + b) for a, b in ((-0.17, 0.0), (0.17, 0.0), (0.17, 0.28), (-0.17, 0.28))][::-1], 0.01, RUST, iron))
    for east, north, a, b, colour in ((-52.64, 435.29, 0.26, 0.17, "#6d6862"), (-49.0, 433.4, 0.2, 0.2, "#77736c"), (-50.3, 432.6, 0.2, 0.2, "#77736c")):
        made.append(slab([np.array([east, north]) + PORT * x + STREET * y for x, y in ((-a, -b), (-a, b), (a, b), (a, -b))][::-1], 0.012, colour, iron))
    for east, north in ((-37.63, 443.67), (-36.14, 445.40), (-34.58, 444.89), (-40.23, 445.73), (-38.49, 447.73)):
        ring = [np.array([east + 0.1 * math.cos(math.radians(turn)), north + 0.1 * math.sin(math.radians(turn))]) for turn in range(0, 360, 36)]
        made.append(slab(ring, 0.026, RUST, iron))
    return made


# ---------------------------------------------------------------- the walls

def boxed(left: float, foot: float, right: float, top: float) -> list[list[float]]:
    return [[left, foot], [right, foot], [right, top], [left, top]]


# How bricks that lie their own way differ from each other: always the same ones.
CHANCE = np.random.default_rng(1105722017)


def brick(outline, front: float, back: float, light: float, warm: float) -> dict:
    """A brick with its own outline, a little lighter or redder than the next."""
    return {"sagoma": [[round(float(x), 3), round(float(y), 3)] for x, y in outline], "da": round(front + float(CHANCE.uniform(-0.008, 0.008)), 3), "a": back,
            "tono": [round(light * float(CHANCE.uniform(0.75, 1.2)), 2), round(warm * float(CHANCE.uniform(0.85, 1.15)), 2)], "di": "mattone"}


def around(line, inner: float, outer: float, wide: float, front: float, back: float, light: float, warm: float, missing=lambda x: False) -> list[dict]:
    """Bricks on edge along a line told from left to right, `inner` to `outer` over it, one every `wide` metres."""
    line = np.array(line, float)
    ways = np.diff(line, axis=0)
    ends = np.concatenate([[0.0], np.cumsum(np.linalg.norm(ways, axis=1))])
    def there(along: float) -> tuple[np.ndarray, np.ndarray]:
        at = np.array([np.interp(along, ends, line[:, 0]), np.interp(along, ends, line[:, 1])])
        ahead = np.array([np.interp(along + 0.12, ends, line[:, 0]) - np.interp(along - 0.12, ends, line[:, 0]),
                          np.interp(along + 0.12, ends, line[:, 1]) - np.interp(along - 0.12, ends, line[:, 1])])
        ahead /= np.linalg.norm(ahead)
        return at, np.array([-ahead[1], ahead[0]])
    made = []
    for index in range(int(ends[-1] / wide)):
        (a, up), (b, beside) = there(index * wide + 0.005), there((index + 1) * wide - 0.005)
        if not missing(float(a[0])):
            high = outer - float(CHANCE.uniform(0.0, 0.03))
            made.append(brick([a + up * inner, b + beside * inner, b + beside * high, a + up * high], front, back, light, warm))
    return made


def arch_line(middle: float, spring: float, radius: float, count: int = 13) -> list[tuple[float, float]]:
    return [(middle + radius * math.cos(math.radians(180 - 180 * step / (count - 1))), spring + radius * math.sin(math.radians(180 * step / (count - 1)))) for step in range(count)]


def tuft(x: float, y: float, out: float, wide: float, tall: float, colour: str) -> dict:
    return {"dove": [x, y], "fuori": out, "lati": [wide, tall], "colore": colour}


GREEN, STRAW = "#75853f", "#c3a45f"


# The top of the wall against the sky, on the photograph of the author made flat (± 3 cm).
TOP = [(5.38, 5.7), (5.27, 5.83), (5.18, 5.9), (4.97, 5.83), (4.79, 5.87), (4.15, 5.8), (3.83, 5.58), (3.61, 5.55), (3.36, 5.61),
       (2.77, 5.6), (2.57, 5.7), (2.41, 5.86), (2.23, 5.88), (0.72, 5.84), (0.39, 5.8), (0.17, 5.69), (0.1, 5.61), (-0.07, 5.55),
       (-0.25, 5.3), (-0.4, 5.24), (-0.53, 5.23), (-0.71, 5.12), (-1.9, 5.12), (-1.95, 5.18), (-2.07, 5.17), (-2.16, 5.23),
       (-2.23, 5.34), (-2.68, 5.34), (-2.8, 5.4), (-2.93, 5.46), (-3.23, 5.63), (-3.33, 5.73), (-3.64, 5.8), (-3.78, 5.73),
       (-4.66, 5.73), (-4.87, 5.68), (-5.08, 5.73), (-5.4, 5.71)]
WALL = [(-5.47, -0.35), (5.5, -0.35), (5.52, 4.25), (5.44, 4.35), (5.44, 4.75), (5.5, 4.95), (5.47, 5.7), *TOP, (-5.47, 5.68), (-5.44, 3.0),
        (-5.5, 1.7)]
# The stones of the arch, one by one, on the same photograph: from the left foot over the key to the right one.
OPENING = [(-3.0, -0.6), (0.07, -0.6), (0.05, 1.8), (-0.02, 2.2), (-0.1, 2.5), (-0.22, 2.77), (-0.42, 3.0), (-0.6, 3.22), (-0.88, 3.47),
           (-1.42, 3.76), (-1.55, 3.81), (-1.72, 3.79), (-2.05, 3.62), (-2.35, 3.42), (-2.62, 3.14), (-2.9, 2.8), (-2.9, 2.72), (-2.97, 2.43),
           (-3.02, 2.0)]
STONES = [
    ([(-3.39, -0.35), (-3.0, -0.35), (-3.0, 0.8), (-3.38, 0.8)], 1.0, 1.0),
    ([(-3.38, 0.8), (-3.0, 0.8), (-3.01, 1.62), (-3.39, 1.62)], 0.9, 1.0),
    ([(-3.39, 1.62), (-3.01, 1.62), (-3.02, 2.0), (-2.97, 2.43), (-3.27, 2.56), (-3.36, 2.1)], 1.05, 1.04),
    ([(-3.25, 2.57), (-2.94, 2.44), (-2.86, 2.76), (-3.15, 2.9)], 0.98, 0.98),
    ([(-3.13, 2.9), (-2.88, 2.79), (-2.62, 3.14), (-2.36, 3.42), (-2.33, 3.5), (-2.49, 3.69), (-2.72, 3.54), (-2.98, 3.2)], 1.12, 1.08),
    ([(-2.36, 3.42), (-2.05, 3.62), (-1.72, 3.79), (-1.64, 3.95), (-1.76, 4.11), (-2.12, 3.95), (-2.49, 3.7), (-2.32, 3.5)], 1.0, 1.03),
    ([(-1.72, 3.79), (-1.55, 3.81), (-1.42, 3.77), (-1.33, 3.95), (-1.29, 4.13), (-1.49, 4.2), (-1.62, 4.19), (-1.76, 4.12), (-1.63, 3.95)], 0.92, 1.0),
    ([(-1.41, 3.74), (-0.89, 3.48), (-0.76, 3.52), (-0.62, 3.8), (-0.92, 3.98), (-1.28, 4.13), (-1.32, 3.94)], 0.9, 0.96),
    ([(-0.88, 3.47), (-0.6, 3.22), (-0.42, 3.0), (-0.23, 2.78), (-0.05, 2.88), (0.11, 2.99), (-0.05, 3.23), (-0.34, 3.57), (-0.62, 3.79), (-0.75, 3.5)], 1.02, 1.0),
    ([(-0.22, 2.77), (-0.1, 2.5), (-0.02, 2.2), (0.05, 1.82), (0.4, 1.82), (0.36, 2.35), (0.26, 2.7), (0.12, 2.98), (-0.04, 2.87)], 1.1, 1.02),
    ([(0.05, 1.82), (0.06, 0.85), (0.4, 0.85), (0.4, 1.82)], 1.15, 0.96),
    ([(0.06, 0.85), (0.07, -0.35), (0.41, -0.35), (0.4, 0.85)], 1.1, 0.98),
]
# The holes the scaffolds left: middle and sides (± 3 cm). The sixth of the top row goes through.
HOLES = [
    (-4.35, 4.94, 0.24, 0.15), (-1.63, 4.98, 0.14, 0.1), (0.25, 4.94, 0.22, 0.14), (1.05, 4.93, 0.24, 0.15), (2.13, 4.95, 0.13, 0.15),
    (4.05, 4.93, 0.15, 0.16), (-3.3, 3.84, 0.2, 0.21), (0.26, 3.89, 0.17, 0.18), (-4.89, 3.54, 0.15, 0.16), (-3.97, 3.54, 0.16, 0.18),
    (-3.05, 3.53, 0.17, 0.17), (0.54, 3.53, 0.17, 0.17), (1.6, 3.55, 0.12, 0.16), (2.73, 3.56, 0.14, 0.16), (3.81, 3.58, 0.14, 0.17),
    (-3.9, 3.12, 0.08, 0.06), (-3.15, 3.11, 0.06, 0.07), (-5.15, 2.22, 0.14, 0.13), (-4.27, 2.21, 0.13, 0.14), (-3.54, 2.27, 0.1, 0.15),
    (3.95, 2.3, 0.12, 0.1), (-5.02, 0.91, 0.13, 0.13), (-4.39, 0.91, 0.15, 0.13), (-3.58, 0.92, 0.12, 0.13), (5.15, 4.5, 0.13, 0.12),
]
# How light and how warm the bricks are, every 0.7 m, on the photograph of the author: against the average of the
# red part of the wall. Where a stump or the footbridge is before the wall nobody saw it.
SHADES = {
    5.6: {-4.5: (1.21, 0.58), -3.8: (1.18, 0.68), 0.4: (1.0, 0.85), 1.8: (1.07, 0.55)},
    4.9: {-5.2: (0.84, 0.82), -4.5: (0.99, 0.77), -3.8: (1.21, 0.63), -3.1: (1.21, 0.62), -2.4: (1.28, 0.6), -1.7: (1.31, 0.5),
          -1.0: (1.37, 0.49), -0.3: (1.19, 0.74), 0.4: (1.0, 0.89), 1.1: (0.78, 1.05), 1.8: (0.88, 0.93), 2.5: (0.94, 0.94),
          3.2: (0.63, 1.01), 3.9: (0.67, 1.14), 4.6: (1.32, 0.65), 5.3: (1.21, 0.5)},
    4.2: {-5.2: (1.07, 0.89), -4.5: (1.13, 0.83), -3.8: (1.0, 0.83), -3.1: (1.2, 0.81), -2.4: (0.92, 0.9), -1.7: (0.9, 0.86),
          -1.0: (0.9, 0.8), -0.3: (0.84, 1.06), 0.4: (1.11, 0.92), 1.1: (1.07, 0.95), 1.8: (1.08, 1.01), 2.5: (1.1, 1.06),
          3.2: (0.92, 1.22), 3.9: (1.05, 1.11), 4.6: (1.29, 0.91), 5.3: (1.25, 0.85)},
    3.5: {-5.2: (1.35, 0.73), -4.5: (1.29, 0.78), -3.8: (1.13, 0.7), -3.1: (1.22, 0.69), 0.4: (1.25, 0.99), 1.1: (1.2, 1.02),
          1.8: (1.21, 0.98), 2.5: (1.16, 1.03), 3.2: (1.08, 1.21), 3.9: (1.04, 1.19), 4.6: (1.15, 1.0)},
    2.8: {-5.2: (1.66, 0.59), -4.5: (1.83, 0.54), -3.8: (1.73, 0.54), 0.4: (1.4, 0.82), 1.1: (1.24, 1.03), 1.8: (1.35, 0.99),
          2.5: (1.2, 1.07), 3.2: (1.2, 1.13), 3.9: (1.25, 1.0)},
    2.1: {-5.2: (1.96, 0.53), -4.5: (2.16, 0.55), -3.8: (2.3, 0.56), 0.6: (2.2, 0.71), 1.3: (1.93, 0.74), 2.6: (1.9, 0.75)},
    1.4: {-5.2: (1.65, 0.5), -4.5: (2.13, 0.52), -3.8: (2.16, 0.57), 0.6: (2.2, 0.6), 2.0: (2.1, 0.62)},
    0.7: {-5.2: (1.13, 0.56), -4.5: (1.9, 0.66), -3.8: (2.1, 0.63), 0.8: (2.0, 0.64)},
    0.0: {-4.5: (1.6, 0.6), -3.8: (1.7, 0.6), 0.8: (1.7, 0.65)},
}


# The other face, towards the bridge of Tiberius, against the same average: an estimate, from the pictures of the town
# (bricks browner and darker than on the front, the low bodies paler).
BEHIND = [(-1.5, 4.9, 0.62, 0.8), (-1.5, 4.4, 0.68, 0.84), (-2.95, 5.0, 0.62, 0.82), (0.1, 5.0, 0.62, 0.82), (-3.2, 3.0, 0.72, 0.8), (0.4, 3.0, 0.72, 0.8),
          (2.8, 5.2, 0.66, 0.95), (2.8, 3.4, 0.74, 0.95), (-4.2, 4.6, 0.72, 0.95), (-4.2, 3.0, 0.8, 0.95), (5.2, 4.0, 0.62, 0.9), (-5.2, 4.0, 0.62, 0.9),
          (2.8, 1.8, 1.3, 0.8), (2.8, 0.9, 1.15, 0.86), (2.8, 0.0, 0.9, 1.05), (0.3, -0.05, 0.75, 1.5), (0.3, 0.45, 1.0, 1.0), (-4.8, 1.8, 1.05, 0.85), (-4.8, 0.4, 0.8, 1.0)]


def the_gate() -> dict:
    ring = 0.37
    back_top = [(5.3, 5.55), (4.9, 5.8), (4.2, 5.72), (3.75, 5.48), (3.3, 5.5), (2.7, 5.52), (2.3, 5.78), (1.4, 5.8), (0.8, 5.74), (0.3, 5.6), (0.12, 5.42)]
    bodies = [
        {"_cosa": "il muro con l'arco, il foglio davanti", "sagoma": WALL, "da": 0, "a": -ring, "davanti": "mattoni", "dietro": "mattoni"},
        {"_cosa": "il nucleo di ciottoli verso il porto", "sagoma": [(0.68, -0.35), (4.95, -0.35), (4.95, 5.78), *back_top[2:], (0.12, 4.28), (0.68, 4.28)],
         "da": -ring, "a": -0.98, "davanti": "niente", "dietro": "ciottoli", "bordi": "sacco", "tono": [0.74, 1.05]},
        {"_cosa": "lo spigolo di mattoni al capo sul porto", "sagoma": [(4.95, -0.35), (5.48, -0.35), (5.46, 5.6), (4.95, 5.78)],
         "da": -ring, "a": -1.02, "davanti": "niente", "dietro": "mattoni"},
        {"_cosa": "la lesena verso il porto", "sagoma": boxed(0.1, -0.35, 0.68, 4.28), "da": -ring, "a": -1.0, "davanti": "niente", "dietro": "mattoni"},
        {"_cosa": "il nucleo di ciottoli verso la strada",
         "sagoma": [(-5.0, -0.35), (-3.42, -0.35), (-3.42, 4.28), (-3.0, 4.28), (-3.02, 5.4), (-3.4, 5.62), (-4.2, 5.66), (-5.0, 5.6)],
         "da": -ring, "a": -0.98, "davanti": "niente", "dietro": "ciottoli", "bordi": "sacco", "tono": [0.74, 1.05]},
        {"_cosa": "la lesena verso la strada", "sagoma": boxed(-3.42, -0.35, -2.98, 4.28), "da": -ring, "a": -1.0, "davanti": "niente", "dietro": "mattoni"},
        {"_cosa": "lo spigolo di mattoni al capo sulla strada", "sagoma": [(-5.46, -0.35), (-5.0, -0.35), (-5.0, 5.6), (-5.44, 5.64)],
         "da": -ring, "a": -1.02, "davanti": "niente", "dietro": "mattoni"},
        {"_cosa": "corpo basso verso il porto, i corsi interi", "sagoma": boxed(0.13, -0.35, 4.95, 0.95),
         "da": -0.98, "a": -3.9, "davanti": "niente", "dietro": "mattoni"},
        {"_cosa": "corpo basso verso il porto, sopra", "sagoma": [(1.1, 0.95), (4.95, 0.95), (4.95, 2.06), (1.1, 2.08)],
         "da": -0.98, "a": -3.9, "davanti": "niente", "dietro": "mattoni"},
        {"_cosa": "la spalla rotta del passaggio: nucleo a vista", "sagoma": [(0.18, 0.95), (1.1, 0.95), (1.1, 2.06), (1.0, 2.07), (0.8, 1.86), (0.62, 1.6), (0.4, 1.3)],
         "da": -0.98, "a": -3.84, "davanti": "niente", "dietro": "sacco", "bordi": "sacco", "tono": [0.92, 1.1]},
        {"_cosa": "la malta bianca lungo il muro, sui due corpi", "sagoma": boxed(1.2, 2.0, 4.9, 2.13), "da": -0.98, "a": -1.2,
         "davanti": "niente", "dietro": "intonaco", "bordi": "intonaco", "tono": [1.3, 0.95]},
        {"_cosa": "la malta bianca, verso la strada", "sagoma": boxed(-6.4, 2.02, -3.3, 2.15), "da": -0.98, "a": -1.2,
         "davanti": "niente", "dietro": "intonaco", "bordi": "intonaco", "tono": [1.3, 0.95]},
        {"_cosa": "i mattoni in file sotto il nucleo", "sagoma": [(0.68, 2.13), (3.9, 2.13), (3.3, 2.42), (2.3, 2.56), (1.3, 2.72), (0.68, 2.86)], "da": -0.9, "a": -1.03,
         "davanti": "niente", "dietro": "mattoni", "bordi": "sacco"},
        {"_cosa": "l'intonaco grigio rimasto inclinato", "sagoma": [(0.95, 2.1), (3.1, 2.1), (3.0, 2.38), (2.5, 2.56), (1.7, 2.36)], "da": -1.02, "a": -1.1,
         "davanti": "niente", "dietro": "intonaco", "bordi": "intonaco", "tono": [0.75, 1.2]},
        {"_cosa": "il blocco tondo di conglomerato sul corpo basso", "sagoma": [(2.7, 2.0), (4.7, 2.0), (4.75, 2.2), (4.4, 2.42), (3.4, 2.44), (2.8, 2.26)], "da": -1.35, "a": -2.35,
         "davanti": "sacco", "dietro": "sacco", "bordi": "sacco", "tono": [0.95, 0.95]},
        {"_cosa": "corpo basso verso la strada",
         "sagoma": [(-6.5, -0.35), (-2.86, -0.35), (-2.86, 1.45), (-3.0, 1.85), (-3.2, 2.08), (-6.5, 2.1)],
         "da": -0.98, "a": -3.45, "davanti": "niente", "dietro": "mattoni"},
        {"_cosa": "il moncone fra il muro e la strada, intonacato fino al cordolo", "sagoma": boxed(-6.9, -0.35, -5.47, 1.65),
         "da": -0.06, "a": -0.98, "davanti": "intonaco", "dietro": "mattoni", "bordi": "mattoni", "tono": [0.72, 1.12]},
        {"_cosa": "il moncone, sopra il cordolo", "sagoma": [(-6.9, 1.65), (-5.47, 1.65), (-5.5, 2.2), (-5.75, 2.1), (-6.0, 2.26), (-6.3, 2.2), (-6.9, 2.28)],
         "da": -0.2, "a": -0.98, "davanti": "mattoni", "dietro": "mattoni", "bordi": "sacco", "tono": [1.4, 0.7]},
    ]
    note = (SOURCES + "MISURATO: posto e verso (310,2 gradi, ± 1), lunghezza (11,0 m, ± 0,25), profilo della cima, conci, buche, toni dei "
            "mattoni (± 3-5 cm sul fronte). STIMA, da immagini del sito del Comune guardate per le forme: tutta la faccia verso il ponte di "
            "Tiberio (nucleo di ciottoli, lesene, mensole) e i due corpi bassi (± 0,2 m). Quote dalla piattaforma, 0,75 m sul mare.")
    stone = lambda outline, front, back, light, warm: {"sagoma": outline, "da": front, "a": back, "tono": [light, warm]}
    # What is left of the ring of bricks over the stones: a thin row that follows them, then bricks on edge, fallen at
    # the crown (the photograph of the author and one of the town, made flat, agree). Behind, a few that lean.
    over = [(-2.98, 3.2), (-2.72, 3.54), (-2.49, 3.7), (-2.12, 3.95), (-1.76, 4.12), (-1.49, 4.2), (-1.28, 4.13), (-0.92, 3.98), (-0.62, 3.8), (-0.34, 3.57), (-0.05, 3.23)]
    ring_of_bricks = [
        *around(over, 0.012, 0.075, 0.2, -0.03, -0.2, 0.95, 1.1, lambda x: x < -2.7 or -1.62 < x < -1.35 or x > -0.45),
        *around(over, 0.09, 0.28, 0.074, -0.07, -0.25, 0.8, 1.15, lambda x: x < -2.62 or -1.66 < x < -0.98 or x > -0.12)]
    leaning = [brick([(x, 4.3), (x + 0.05, 4.29), (x + 0.15, 4.42), (x + 0.1, 4.44)], -0.352, -0.42, 0.8, 1.2) for x in np.arange(-3.0, -1.75, 0.085)]
    return {
        "_cosa": "Porta Galliana: il muro con l'arco acuto, com'è oggi.", "_nota": note, "piede": geo(FOOT), "verso": 310.15, "quota": PLATFORM,
        "corpi": bodies, "aperture": [OPENING],
        "rilievi": [
            {"_cosa": "lo zoccolo a sinistra, fino al cordolo", "sagoma": boxed(-5.52, -0.4, -3.39, 1.66), "sporge": 0.055},
            {"_cosa": "lo zoccolo a destra", "sagoma": boxed(0.41, -0.4, 5.6, 1.62), "sporge": 0.05},
            {"_cosa": "l'archivolto caduto sopra la chiave",
             "sagoma": [(-2.75, 3.72), (-2.5, 3.72), (-1.77, 4.13), (-1.49, 4.21), (-1.2, 4.1), (-0.6, 3.81), (-0.3, 3.56), (-0.12, 3.6), (-0.2, 3.95),
                        (-0.6, 4.28), (-1.1, 4.44), (-1.7, 4.43), (-2.2, 4.25)], "sporge": -0.09},
            {"_cosa": "la crepa in alto a destra", "sagoma": [(3.42, 5.75), (3.5, 5.2), (3.72, 4.85), (4.05, 4.38), (4.12, 4.45), (4.02, 4.8), (3.95, 5.3), (3.7, 5.75)],
             "sporge": -0.07},
        ],
        "buche": [{"centro": [x, y], "lati": [wide, high], "fonda": 0.33} for x, y, wide, high in HOLES] + [{"centro": [3.14, 4.95], "lati": [0.2, 0.21]}]
        + [{"faccia": "dietro", "centro": [x, 0.72], "lati": [0.15, 0.15], "fonda": 0.4} for x in (1.55, 2.62, 3.75)]
        + [{"_cosa": "due buche slabbrate, nel corpo verso la strada", "faccia": "dietro", "centro": [x, 1.2], "lati": [wide, 0.16], "fonda": 0.4} for x, wide in ((-4.1, 0.22), (-4.72, 0.26))],
        "conci": [stone(outline, 0.01, -ring - 0.01, light, warm) for outline, light, warm in STONES] + [
            stone([(-5.5, 1.64), (-4.2, 1.65), (-3.05, 1.6), (-3.05, 1.67), (-4.2, 1.73), (-5.5, 1.71)], 0.11, 0.0, 1.25, 0.95),
            stone([(0.43, 1.6), (1.5, 1.61), (1.5, 1.69), (0.43, 1.68)], 0.09, 0.0, 1.2, 0.95),
            stone([(0.02, 3.52), (0.95, 3.5), (0.97, 3.66), (0.04, 3.68)], -0.92, -1.17, 1.05, 0.95),
            stone([(-3.55, 3.54), (-2.84, 3.55), (-2.82, 3.69), (-3.52, 3.7)], -0.92, -1.15, 1.05, 0.95),
            # What kept the wheels off the jamb, on the side of the port.
            stone([(0.14, -0.35), (0.44, -0.35), (0.42, 0.95), (0.16, 0.98)], -0.45, -0.78, 1.0, 0.98),
            # A patch of pale stone let into the right jamb.
            stone([(0.075, 0.55), (0.4, 0.55), (0.4, 1.0), (0.075, 1.0)], 0.02, -0.1, 1.7, 0.85),
            # Two pebbles left on the broken top.
            stone([(2.25, 5.84), (2.42, 5.84), (2.38, 5.95), (2.28, 5.95)], -0.12, -0.3, 1.6, 0.8),
            *ring_of_bricks, *leaning,
        ],
        "ciuffi": [
            {"_cosa": "l'erba secca in cima, sopra l'arco", **tuft(-1.25, 5.08, -0.28, 0.75, 0.55, STRAW)}, tuft(-0.75, 5.08, -0.24, 0.4, 0.35, STRAW),
            tuft(-5.1, 5.7, -0.3, 0.3, 0.2, GREEN), tuft(-4.5, 5.7, -0.2, 0.25, 0.16, GREEN), tuft(-3.55, 5.66, -0.4, 0.3, 0.2, STRAW),
            tuft(-3.12, 4.86, 0.0, 0.16, 0.12, GREEN), tuft(-3.62, 4.68, -0.02, 0.18, 0.12, GREEN), tuft(3.9, 5.3, -0.9, 0.4, 0.22, STRAW)],
        "toni": [{"letti": [[x, y, *shade] for y, row in SHADES.items() for x, shade in row.items()]},
                 {"faccia": "dietro", "letti": BEHIND}],
    }


def the_stumps() -> list[dict]:
    frame = {"piede": geo(FOOT), "verso": 310.15, "quota": PLATFORM}
    right = {
        "_cosa": "Porta Galliana: il rudere fra la passerella e il muro sul porto.",
        "_nota": SOURCES + "Fronte misurato (± 5 cm); spessore dall'ortofoto (± 0,2 m); il retro è una STIMA. DA FOTOGRAFARE.", **frame,
        "corpi": [{"sagoma": [(0.02, -0.75), (3.75, -0.75), (3.75, 2.3), (3.0, 2.12), (2.5, 2.0), (2.45, 1.95), (2.3, 1.9), (1.62, 1.87), (1.5, 1.92), (1.2, 1.92),
                              (1.1, 1.78), (0.9, 1.8), (0.85, 1.9), (0.3, 1.91), (-0.02, 1.82), (-0.12, 1.7), (-0.18, 1.32), (-0.3, 1.25), (-0.27, 0.8), (-0.14, 0.3), (-0.12, -0.2)],
                   "da": 4.95, "a": 3.6, "davanti": "mattoni", "dietro": "mattoni", "bordi": "sacco", "tono": [1.0, 0.9]}],
        "rilievi": [
            {"_cosa": "le due nicchiette", "sagoma": [(0.01, 0.82), (0.39, 0.82), (0.39, 1.05), (0.34, 1.17), (0.2, 1.23), (0.06, 1.17), (0.01, 1.05)], "sporge": -0.08},
            {"sagoma": [(0.58, 0.82), (0.96, 0.82), (0.96, 1.05), (0.91, 1.17), (0.77, 1.23), (0.63, 1.17), (0.58, 1.05)], "sporge": -0.08},
            {"_cosa": "il corso che sporge sopra le nicchiette", "sagoma": boxed(-0.1, 1.42, 1.03, 1.56), "sporge": 0.05},
            {"_cosa": "il cratere in cima", "sagoma": [(1.28, 1.45), (2.18, 1.43), (2.32, 1.62), (2.1, 1.74), (1.3, 1.72)], "sporge": -0.16}],
        "buche": [{"centro": [2.25, 1.57], "lati": [0.17, 0.14], "fonda": 0.5}],
        "conci": [*around(arch_line(0.2, 1.05, 0.19), 0.0, 0.13, 0.072, 4.975, 4.8, 1.3, 0.85), *around(arch_line(0.77, 1.05, 0.19), 0.0, 0.13, 0.072, 4.975, 4.8, 1.3, 0.85)],
        "toni": [{"letti": [[0.5, 0.7, 2.3, 0.5], [0.5, 0.1, 1.7, 0.58], [1.5, 0.25, 1.6, 0.62], [1.3, -0.1, 1.1, 0.78], [2.4, 0.3, 1.8, 0.58], [2.4, 1.2, 1.75, 0.6],
                            [0.4, 1.7, 2.3, 0.5], [1.7, 1.6, 1.3, 0.62], [3.3, 0.6, 1.8, 0.58], [3.3, 1.7, 2.0, 0.55]]}],
        "ciuffi": [tuft(1.55, 1.5, 4.93, 0.16, 0.12, GREEN), tuft(1.75, 1.88, 4.2, 0.2, 0.14, GREEN)],
    }
    left = {
        "_cosa": "Porta Galliana: il rudere fra la passerella e la strada, con la sua coda bassa.",
        "_nota": SOURCES + "Fronte misurato (± 5 cm); spessore dall'ortofoto (± 0,2 m); il retro è una STIMA. DA FOTOGRAFARE.", **frame,
        "corpi": [{"sagoma": [(-4.72, -0.75), (-2.85, -0.75), (-2.8, 0.58), (-3.0, 0.74), (-3.12, 0.92), (-3.5, 1.02), (-3.9, 0.86), (-4.12, 0.7),
                              (-4.4, 0.26), (-4.68, 0.1)], "da": 4.95, "a": 3.7, "davanti": "mattoni", "dietro": "sacco", "bordi": "sacco"},
                  {"sagoma": boxed(-7.6, -0.75, -4.72, -0.06), "da": 4.85, "a": 3.95, "davanti": "mattoni", "dietro": "mattoni", "bordi": "sacco"},
                  {"sagoma": [(-7.4, -0.75), (-4.6, -0.75), (-4.7, 0.02), (-5.6, 0.0), (-7.4, 0.06)], "da": 3.7, "a": 3.25, "davanti": "sacco",
                   "dietro": "sacco", "bordi": "sacco"},
                  {"_cosa": "la soglia bassa di pietra davanti", "sagoma": [(-7.6, -0.75), (-4.5, -0.75), (-4.6, -0.17), (-7.6, -0.15)], "da": 5.12, "a": 4.8, "davanti": "sacco",
                   "dietro": "niente", "bordi": "sacco", "tono": [1.25, 0.9]}],
        "toni": [{"letti": [[-3.3, 0.3, 1.7, 0.5], [-4.2, 0.0, 1.5, 0.5], [-6.0, -0.3, 1.1, 0.5]]}],
    }
    return [right, left]


def the_rim() -> list[dict]:
    """The rim of old bricks around the platform: one by one, on what carries them, a little higher than one stands."""
    note = (SOURCES + "Fascia di mattoni vecchi di recupero, di piatto: larghezze e quota misurate (± 5 cm e ± 1 cm); quanti e come sono messi è una STIMA.")
    lying = lambda what, foot, towards, stretches, wide, level=PLATFORM - SUNK: {
        "_cosa": f"Porta Galliana: la fascia di cotto attorno alla piattaforma, {what}.", "_nota": note, "piede": geo(foot), "verso": towards,
        "quota": round(level + 0.018, 3),
        "corpi": [{"sagoma": boxed(a, -0.284, b, 0.0), "da": 0.012, "a": -wide, "davanti": "mattoni", "dietro": "niente", "tono": [1.6, 0.68]} for a, b in stretches]}
    street, port_side = platform(0.0, 0.0), platform(4.0, 0.0)
    reach = lambda aside: round(float(np.linalg.norm(platform(aside, x=BASIN_END) - platform(aside, 0.0))), 3)
    head = port_side - street
    long = float(np.linalg.norm(head))
    across = lambda place: round(float((place - port(BASIN_END, 0.42)) @ STREET), 3)
    return [
        lying("verso la strada", street, 41.5, [(0.0, reach(0.0))], RIM[0]),
        lying("verso il porto", port_side, 221.5, [(-reach(4.0), 0.0)], RIM[1]),
        lying("in testa, ai lati della passerella", port_side, round(math.degrees(math.atan2(-head[0], -head[1])) % 360, 2),
              [(RIM[1], 1.18), (2.84, long - RIM[0])], RIM[2]),
        # Along the end of the basin, as far as the drain, on both sides of the gravel.
        lying("in fondo alla vasca, lungo la canaletta", port(BASIN_END, 0.42), 134.0,
              [(0.0, across(platform(4.0 - RIM[1], x=BASIN_END))), (across(platform(RIM[0], x=BASIN_END)), across(street_wall(BASIN_END)) - 0.02)], DRAIN - 0.08 - BASIN_END, PLATFORM - 0.02),
    ]


def the_port_wall() -> dict:
    """The wall on the port seen from the hollow, from beside the gate to where its bracket ends."""
    ends = (-5.2, 23.2)
    # As thick as on the picture from the air. Its foot goes down to the quay on the water; what of it is under the
    # basin and the garden nobody sees.
    back = -1.9
    ground = [(ends[0], -0.35), (3.4, -0.35), (3.5, -0.7), (7.4, -0.7), (7.5, -0.15), (13.0, -0.05), (17.8, 0.55), (ends[1], 1.15)]
    foot = lambda top: [*ground, (ends[1], top), (ends[0], top)]
    band = lambda low, top, end: {"sagoma": boxed(ends[0], low, end, top), "da": 0.05, "a": -0.02, "davanti": "mattoni", "dietro": "niente",
                                  "tono": [1.5, 0.75]}
    return {
        "_cosa": "Porta Galliana: il muro sul porto visto dall'incavo: ciottoli a fasce di mattoni, la mensola di conglomerato, il parapetto rifatto.",
        "_nota": SOURCES + "MISURATE le quote delle fasce e della mensola (± 0,1 m) nei primi cinque metri dalla vasca; la mensola finisce rotta "
        "a 23 m (STIMA ± 0,5, da un'immagine del sito del Comune messa in posa). Lo spessore (1,9 m) viene dall'ortofoto (± 0,3); che la faccia "
        "sull'acqua sia di mattoni è una STIMA (nessuna immagine la mostra). DA FOTOGRAFARE.",
        "piede": geo(CORNER), "verso": 44.0, "quota": PLATFORM,
        "corpi": [
            {"sagoma": foot(2.05), "da": 0, "a": -1.2, "davanti": "sassi", "dietro": "niente", "bordi": "niente", "tono": [1.0, 1.05]},
            band(0.21, 0.36, 14.5), band(0.74, 0.88, 18.5), {**band(1.21, 1.35, 2.4), "sagoma": boxed(0.2, 1.21, 2.4, 1.35)}, band(1.92, 2.06, ends[1]),
            {"_cosa": "la mensola", "sagoma": [(-1.4, 2.12), (11.0, 2.06), (22.7, 1.92), (22.97, 2.3), (22.4, 2.46), (11.0, 2.56), (-1.1, 2.6), (-1.6, 2.35)], "da": 0.34, "a": -0.3,
             "davanti": "sacco", "dietro": "niente", "bordi": "sacco", "tono": [1.15, 0.9]},
            {"sagoma": boxed(ends[0], 2.05, ends[1], 3.12), "da": -0.24, "a": -1.2, "davanti": "mattoni", "dietro": "niente", "bordi": "niente", "tono": [1.5, 0.65]},
            {"_cosa": "il capo del muro, dove il giardino comincia", "sagoma": boxed(ends[1] - 0.06, 1.0, ends[1], 3.12), "da": -0.1, "a": -0.6, "davanti": "niente", "dietro": "niente",
             "bordi": "mattoni", "tono": [1.5, 0.65]},
            {"_cosa": "i sassi scoperti sotto l'intonaco del parapetto", "sagoma": [(ends[0], 2.7), (0.9, 2.7), (1.0, 3.1), (0.0, 3.15), (ends[0], 3.08)], "da": -0.198, "a": -0.3,
             "davanti": "sacco", "dietro": "niente", "bordi": "niente", "tono": [1.2, 0.95]},
            {"_cosa": "il tubo chiaro lungo la mensola", "sagoma": [(-0.6, 2.62), (22.3, 2.47), (22.3, 2.5), (-0.6, 2.65)], "da": 0.02, "a": -0.01, "davanti": "intonaco",
             "dietro": "niente", "bordi": "intonaco", "tono": [1.35, 0.9]},
            {"_cosa": "il parapetto intonacato, con l'orlo che si è staccato",
             "sagoma": [(ends[0], 2.86), (-3.4, 2.86), (-3.0, 2.98), (-2.0, 3.0), (-1.45, 2.94), (-0.95, 2.78), (-0.1, 2.76), (0.05, 3.02), (0.5, 3.08), (0.92, 3.06), (0.82, 2.74),
                        (1.3, 2.98), (2.2, 3.0), (3.2, 3.0), (5.0, 2.95), (8.0, 2.9), (12.0, 3.0), (16.0, 2.9), (20.0, 3.02), (ends[1], 2.95), (ends[1], 3.4), (ends[0], 3.58)], "da": -0.19, "a": back, "davanti": "intonaco",
             "dietro": "lontano", "bordi": "intonaco", "tono": [1.0, 1.15]},
            {"_cosa": "la faccia sull'acqua", "sagoma": boxed(ends[0], -0.6, ends[1], 3.02), "da": -1.2, "a": back, "davanti": "niente", "dietro": "lontano",
             "bordi": "mattoni", "tono": [1.1, 0.8]},
        ],
        # A course of bricks upright over the first band: read from one end of the basin to the other, in two stretches.
        "conci": [brick(boxed(x, 0.37, x + 0.062, 0.37 + high), 0.05, -0.05, 1.55, 0.7)
                  for start, end in ((0.15, 1.95), (2.7, 4.7)) for x, high in ((x, float(CHANCE.uniform(0.11, 0.15))) for x in np.arange(start, end, 0.074))],
        "ciuffi": [tuft(-0.5, 2.12, 0.3, 0.25, 0.14, GREEN), tuft(4.6, 2.55, 0.1, 0.2, 0.12, GREEN), tuft(9.5, 2.5, 0.05, 0.25, 0.14, GREEN), tuft(15.5, 2.5, 0.1, 0.2, 0.12, STRAW)],
    }


def the_garden_wall() -> dict:
    """The same wall beside the lawn, beyond the end of its bracket: broad and of rubble below, set back and of bricks above."""
    start, end, set_back, back = 23.18, 39.6, -0.42, -1.55
    bank = [(start, 0.6), (31.0, 1.0), (36.4, 1.3), (end, 1.9), (end, 2.1), (33.1, 1.72), (33.0, 1.95), (28.6, 1.95), (28.5, 2.12), (start, 2.12)]
    return {
        "_cosa": "Porta Galliana: il muro sul porto lungo il giardino, oltre la fine della mensola: largo e di sassi in basso, arretrato e di mattoni sopra.",
        "_nota": SOURCES + "Forme da un'immagine del sito del Comune messa in posa: STIMA (cima a 4,1 m sul mare ± 0,15; risega ± 0,2). La faccia sull'acqua non si vede in nessuna "
        "immagine: STIMA. DA FOTOGRAFARE.",
        "piede": geo(CORNER), "verso": 44.0, "quota": PLATFORM,
        "corpi": [
            {"_cosa": "la parte larga, di sassi e mattoni rotti", "sagoma": bank, "da": 0.0, "a": -0.75, "davanti": "sacco", "dietro": "niente", "bordi": "sacco", "tono": [1.05, 1.05]},
            {"sagoma": [(start, 1.7), (end, 1.7), (end, 2.6), (37.5, 2.95), (36.0, 3.2), (30.0, 3.3), (start, 3.38)], "da": set_back, "a": back, "davanti": "lontano", "dietro": "lontano",
             "bordi": "mattoni", "tono": [1.75, 0.62]},
            {"_cosa": "l'intonaco rimasto in alto", "sagoma": [(start, 2.95), (25.5, 2.85), (27.2, 3.0), (30.0, 2.8), (33.5, 2.95), (36.0, 2.9), (36.0, 3.19), (30.0, 3.29), (start, 3.37)],
             "da": set_back + 0.05, "a": set_back - 0.05, "davanti": "intonaco", "dietro": "niente", "bordi": "niente", "tono": [1.05, 1.05]},
            {"_cosa": "la faccia sull'acqua", "sagoma": boxed(start, -0.6, end, 1.7), "da": -1.2, "a": back, "davanti": "niente", "dietro": "lontano", "bordi": "niente", "tono": [1.1, 0.8]},
        ],
        "rilievi": [{"_cosa": "una fessura", "sagoma": boxed(x, 1.7, x + 0.09, 3.4), "sporge": -0.1} for x in (26.9, 32.2)],
        "ciuffi": [tuft(24.5, 3.36, -0.9, 0.3, 0.16, STRAW), tuft(28.9, 1.9, -0.2, 0.3, 0.2, GREEN), tuft(34.0, 1.75, -0.25, 0.35, 0.25, GREEN)],
    }


def beside_the_pebbles() -> list[dict]:
    """The same wall upstream of the gate: beside the pebbles, then beside the steps, where it turns a little."""
    note = (SOURCES + "Accanto all'acciottolato: quote della cornice a dentelli e della cima (± 0,1 m) da un'immagine del sito del Comune "
            "raddrizzata con la posa ricavata dagli altri rilievi: STIMA. Lungo la scala continua uguale: STIMA. DA FOTOGRAFARE.")
    BACK = -0.5
    made = []
    turn = port(-16.5, stair_edge(-16.5) - 0.42)
    for start, end, name in ((turn, port(-5.6, 0.12), "accanto all'acciottolato"), (port(-31.0, stair_edge(-31.0) - 0.1), turn, "lungo la scala di gradoni")):
        way = end - start
        long = round(float(np.linalg.norm(way)), 2)
        by_steps = name.endswith("gradoni")
        # Beside the steps the foot of the wall climbs with them.
        low = [[0.0, 1.85], [long, -0.35], [long, 2.05], [0.0, 2.05]] if by_steps else boxed(0.0, -0.35, long, 2.05)
        # The side on the water goes down to the quay all along.
        under = [{"_cosa": "la faccia sull'acqua, sotto i gradoni", "sagoma": [[0.0, -0.6], [long, -0.6], [long, -0.35], [0.0, 1.85]], "da": -0.05, "a": BACK,
                  "davanti": "niente", "dietro": "lontano", "bordi": "niente"}] if by_steps else []
        made.append({
            "_cosa": f"Porta Galliana: il muro sul porto {name}.", "_nota": note, "piede": geo(start),
            "verso": round(math.degrees(math.atan2(way[0], way[1])) % 360, 2), "quota": PLATFORM,
            "corpi": [
                {"sagoma": low, "da": 0, "a": BACK, "davanti": "mattoni" if not by_steps else "lontano", "dietro": "lontano", "tono": [1.75, 0.62]},
                # The cornice: four rows, each further out than the one below.
                *({"_cosa": "la cornice, una fila", "sagoma": boxed(0.0, 2.05 + 0.142 * row, long, 2.05 + 0.142 * (row + 1)), "da": 0.035 * (row + 1), "a": BACK, "davanti": "mattoni" if not by_steps else "lontano",
                   "dietro": "lontano", "tono": [1.55 - 0.15 * (row % 2), 0.62]} for row in range(4)),
                {"sagoma": boxed(0.0, 2.62, long, 3.75), "da": -0.06, "a": BACK, "davanti": "mattoni" if not by_steps else "lontano", "dietro": "lontano", "tono": [0.85, 0.6]},
                *under,
            ],
            **({} if by_steps else walled_window(long)),
        })
    return made


def walled_window(long: float) -> dict:
    """What one sees in the wall beside the pebbles: an arch walled up at the foot, three holes, a pale stone that juts out."""
    middle = 3.7
    return {
        "rilievi": [{"_cosa": "un arco murato in basso", "sagoma": [(middle - 0.42, -0.35), (middle + 0.42, -0.35), *reversed(arch_line(middle, 0.2, 0.42))], "sporge": -0.14}],
        "buche": [{"centro": [x, y], "lati": [0.16, 0.14], "fonda": 0.3} for x, y in ((9.3, 1.32), (7.9, 0.98), (6.3, 0.56))],
        "conci": [*around(arch_line(middle, 0.2, 0.42), 0.0, 0.2, 0.074, 0.02, -0.12, 1.2, 0.95),
                  {"_cosa": "una pietra bianca che sporge", "sagoma": [(long - 1.5, 2.3), (long - 0.35, 2.36), (long - 0.35, 2.68), (long - 1.5, 2.66)], "da": 0.3, "a": 0.0, "tono": [1.75, 0.9]}],
        "ciuffi": [tuft(x, 2.62, 0.02, 0.3, 0.2, colour) for x, colour in ((1.0, GREEN), (2.6, STRAW), (5.2, GREEN), (8.4, GREEN))],
    }


def beside() -> dict[str, dict]:
    """What the words of the map can say: walls and railings around the hollow."""
    places = lambda points: [geo(point) for point in points]
    return {
        "nuovo/galliana-ringhiera-strada": {
            "_cosa": "Porta Galliana: la ringhiera di corten in cima al muro che regge via Bastioni Settentrionali, fino alla rotonda. Posto "
                     "dall'ortofoto e dal laser (± 0,3 m); alta 1,1 m, montanti ogni metro (fotografia dell'autore, STIMA). DA DISEGNARE SU OPENSTREETMAP.",
            "punti": places(beside_the_street(0.2)), "barrier": "fence", "fence_type": "railing",
            "post:spacing": 1.0, "colour": RUST, "height": 1.1},
    }


def light(what: str, place, high: float, towards: float, tilt: float, beam: float, far: float, housing: str = f"tube {RUST}") -> dict:
    return {
        "_nota": f"Porta Galliana: {what}. SI VEDE, spento, nelle immagini di giorno (posto ± 0,5 m). STIMA: dove guarda, apertura, portata, colore.",
        "punti": [geo(place)], "light_source": "floodlight", "light:height": high, "light:direction": towards, "light:tilt": tilt,
        "light:beam": beam, "light:range": far, "light:colour": "#ffd2a0", "light:housing": housing}


def lights() -> dict[str, dict]:
    """What lights the hollow at night: cylinders of corten on the walls, grey cubes in the lawn along the path."""
    made = {
        "vasca-alto": light("cilindro di corten sul muro di strada, verso l'arco", np.array([-39.35, 436.75]), 2.3, 290, 12, 70, 15),
        "vasca-basso": light("cilindro di corten sul muro di strada, verso i ruderi", np.array([-39.25, 436.9]), 1.9, 325, 0, 80, 10),
        "ponte-alto": light("cilindro di corten sul muro di strada, verso la faccia dei ciottoli", np.array([-51.35, 429.3]), 2.45, 35, 12, 70, 15),
        "ponte-basso": light("cilindro di corten sul muro di strada, verso i gradoni", np.array([-51.45, 429.25]), 2.1, 300, 0, 80, 11),
        "mensola-1": light("cilindro sotto la mensola, sulla vasca", port(2.5, 0.35), 2.2, 134, 0, 90, 8),
        "mensola-2": light("cilindro sotto la mensola, sul prato", port(17.0, 0.35), 1.5, 134, 0, 90, 8),
        "parapetto": light("cilindro sul parapetto del muro sul porto, verso l'arco", port(-0.4, 0.2), 3.3, 214, 0, 80, 12),
    }
    cubes = [(-31.5, 451.4), (-29.4, 453.9), (-27.2, 456.7), (-25.3, 459.1), (-23.4, 461.4), (-21.8, 463.6)]
    for index, cube in enumerate(cubes, 1):
        made[f"cubo-{index}"] = light("faretto a cubo nell'erba, lungo il vialetto", np.array(cube), 0.28, 134, 0, 120, 5, "block #7d7f7e")
    for index, x in enumerate((-18.3, -20.1, -21.9, -25.0, -27.2), 1):
        made[f"gradoni-{index}"] = light("faretto a cubo nel prato, lungo i gradoni", port(x, stair_edge(x) + STAIR[2] + 0.35), 0.28, 314, 0, 120, 5, "block #7d7f7e")
    return {f"nuovo/galliana-luce-{name}": entry for name, entry in made.items()}


def green() -> dict[str, dict]:
    """The trees of the garden, and the creeper on the wall of the street."""
    made = {
        "nuovo/galliana-pino": {
            "_cosa": "Porta Galliana: il pino domestico coi tutori in mezzo al prato. Posto, altezza (5,6 m) e chioma (4,7 m) da un'immagine del sito del "
                     "Comune messa in posa: STIMA (± 1 m, ± 0,4 m). DA DISEGNARE SU OPENSTREETMAP.",
            "punti": [geo((-25.4, 460.2))], "natural": "tree", "species": "Pinus pinea", "height": 5.6, "diameter_crown": 4.7},
        "node/14148049615": {"_cosa": "Cipresso di Porta Galliana verso la rotonda: specie e altezza da un'immagine del sito del Comune messa in posa (STIMA).",
                             "species": "Cupressus sempervirens", "height": 4.0, "diameter_crown": 0.6},
        "node/14148049616": {"_cosa": "Cipresso di Porta Galliana verso la vasca: specie e altezza da un'immagine del sito del Comune messa in posa (STIMA).",
                             "species": "Cupressus sempervirens", "height": 3.2, "diameter_crown": 0.55},
    }
    # Along the lawn by the steps, and along the path from beyond the basin: how high at each end, over what is under it.
    creeper = [(-17.4, -23.5, 2.9), (-23.7, -28.4, 1.7), (14.2, 20.0, 2.9), (20.0, 27.0, 2.6), (27.0, 33.0, 2.2)]
    for index, (start, end, high) in enumerate(creeper, 1):
        steps = np.linspace(start, end, 5)
        near = [street_wall(float(x)) - STREET * 0.24 for x in steps]
        far = [street_wall(float(x)) - STREET * 0.03 for x in steps[::-1]]
        ring = [*near, *far]
        made[f"nuovo/galliana-rampicante-{index}"] = {
            "_cosa": "Porta Galliana: il rampicante sul muro di strada. Visto in fotografia; da dove a dove è una STIMA (± 1 m).",
            "punti": [geo(place) for place in (*ring, ring[0])], "natural": "shrubbery", "habit": "climbing", "height": high, "colour": "#47622c"}
    return made


def water() -> dict[str, dict]:
    """What stands in the two halves of the basin: still, a hand and a half deep, one sees its floor."""
    halves = {
        "porto": [gate(3.32, 4.9), port(3.5, 0.42), port(BASIN_END, 0.42), platform(3.9, x=BASIN_END), platform(3.9, 0.1), gate(-1.6, 8.45), gate(-1.6, 4.9)],
        "strada": [gate(-1.6, 4.9), gate(-1.6, 8.45), platform(0.1, 0.1), platform(0.1, x=BASIN_END), street_wall(BASIN_END), street_wall(4.3), street_end(4.9)],
    }
    return {f"nuovo/galliana-acqua-{name}": {
        "_cosa": "Porta Galliana: l'acqua della vasca. Pelo a 0,45 m sul mare, 0,3 sotto la piattaforma (fotografia ricostruita, ± 0,05); quanto è fonda è "
                 "una STIMA. DA DISEGNARE SU OPENSTREETMAP.",
        "punti": [geo(place) for place in (*places, places[0])], "natural": "water", "water": "reflection_pool", "depth": 0.35,
        "surface:colour": "#b4c49c"}
        for name, places in halves.items()}


def iron() -> dict[str, dict]:
    """The sheets of corten that hold the lawns, and the lamps on their masts."""
    edge = lambda x: port(x, stair_edge(x) + STAIR[2] + 0.03)
    sheet = lambda what, places, high: {
        "_cosa": f"Porta Galliana: {what}. Posto dall'ortofoto (± 0,2 m), altezza dal laser (± 0,1).", "punti": [geo(place) for place in places],
        "barrier": "wall", "material": "metal_sheet", "colour": RUST, "height": high, "width": 0.04, "coping": "no"}
    made = {
        "nuovo/galliana-bordo-prato-basso": sheet("la lama di corten che regge il prato sopra le pedane", [edge(-16.9), street_wall(-16.9)], 0.68),
        "nuovo/galliana-bordo-prato-alto": sheet("la lama di corten fra le due balze del prato", [edge(-23.58), street_wall(-23.58)], 0.46),
    }
    stele = np.array([-69.0, 424.5])
    for index, aside in enumerate((-0.085, 0.085), 1):
        made[f"nuovo/galliana-stele-{index}"] = {
            "_cosa": "Porta Galliana: una delle due lastre della stele di corten in cima ai gradoni, senza le sue scritte. Posto dall'ortofoto (± 0,4 m); misure STIMA "
                     "da un'immagine del sito del Comune.",
            "punti": [geo(stele + STREET * aside + PORT * along) for along in (-0.3, 0.3)], "barrier": "wall", "material": "metal_sheet", "colour": "#93502f",
            "height": 2.45, "width": 0.155, "coping": "no"}
    made["nuovo/galliana-paracarro"] = {
        "_cosa": "Porta Galliana: il paracarro di pietra all'angolo del prato, in cima. Posto STIMA (± 0,5 m).",
        "punti": [geo((-65.35, 422.75))], "barrier": "bollard", "bollard:shape": "stone", "height": 0.8}
    for index, place in enumerate([(-57.2, 433.75), (-38.1, 452.1), (-23.9, 467.4)], 1):
        made[f"nuovo/galliana-lampione-{index}"] = {
            "_cosa": "Porta Galliana: lampione di corten contro il muro sul porto, col braccio verso l'acqua. Posto e verso dall'ortofoto (± 0,4 m); "
                     "altezza (7 m) STIMA.",
            "punti": [geo(place)], "highway": "street_lamp", "lamp_mount": "bent_mast", "height": 7, "direction": 314}
    return made


def blind_arch() -> dict:
    """The low arch of brick somebody left in sight in the plaster of the wall of the street."""
    start, end = street_wall(-5.1), street_wall(-1.9)
    way = (start - end) / np.linalg.norm(start - end)
    middle = np.array([-40.15, 435.74])
    foot = end + way * float((middle - end) @ way) + np.array([way[1], -way[0]]) * 0.02
    place = lambda wide, high, turn: (round(wide * math.cos(math.radians(turn)), 3), round(-0.22 + high * math.sin(math.radians(turn)), 3))
    # Bricks on edge around it, one after the other, none quite like the next.
    count, shades = 27, np.random.default_rng(1105722017)
    bricks = []
    for index in range(count):
        low, high = (180 * index / count + 0.5, 180 * (index + 1) / count - 0.5)
        out = 0.05 + float(shades.uniform(-0.012, 0.006))
        bricks.append({"sagoma": [place(0.52, 0.7, low), place(0.77, 0.97, low), place(0.77, 0.97, high), place(0.52, 0.7, high)],
                       "da": round(out, 3), "a": -0.1, "tono": [round(float(shades.uniform(0.5, 0.95)), 2), round(float(shades.uniform(1.1, 1.6)), 2)]})
    inside = [place(0.54, 0.72, turn) for turn in range(0, 181, 15)]
    return {
        "_cosa": "Porta Galliana: l'arco cieco di mattoni nel muro di strada.",
        "_nota": SOURCES + "Posto e misure (largo 1,5 m, alto 0,95 sull'acciottolato) da un'immagine del sito del Comune messa in posa: STIMA ± 0,15 m.",
        "piede": geo(foot), "verso": round(math.degrees(math.atan2(way[0], way[1])) % 360, 2), "quota": PLATFORM,
        "corpi": [{"sagoma": inside, "da": 0.012, "a": -0.1, "davanti": "intonaco", "dietro": "niente", "bordi": "niente", "tono": [0.62, 0.95]}],
        "conci": bricks,
    }


def yellow_house() -> dict[str, dict]:
    """The yellow house of three floors one sees over the wall, and the lower body that fills its corner."""
    corner, low = (-57.9, 410.2), (-60.03, 413.0)
    note = ("Misurata su un'immagine del sito del Comune messa in posa coi punti di Porta Galliana: gli spigoli della casa, non usati nel conto, tornano "
            "entro 2 punti a 35 m. STIMA (± 0,2 m): gronda 9,0 m sulla strada, finestre 3,2-4,6 e 6,3-7,7. ")
    return {
        "way/223826803": {
            "_cosa": "La casa gialla a tre piani di fronte a Porta Galliana.",
            "case": [{
                "_nota": note + "Sulla strada sei assi letti di scorcio; retro e fianco verso il palazzo non visti. DA FOTOGRAFARE.",
                "da": geo((-62.8, 410.8)), "a": geo((-77.0, 399.6)), "profonda": 13, "fianchi": "isolato", "gronda": 9.0, "building:levels": 3,
                "building:material": "plaster", "building:colour": "#cfc58f", "roof:shape": "hipped", "persiane": "no",
                "marcapiani": "no", "grondaia": "#4a3a30",
                "muri": {
                    "finiture": "#b9b083", "fasce": "3.08-3.14x0.02",
                    # Seen: the side towards the gate, but for what the lower body hides. Of the street front only the first
                    # three axes, edge on: narrow windows without shutters, three shops under awnings: how wide is an estimate.
                    "sinistra": "finestra@4.2:3.2-4.6x1.0 tapparella #e4e4de; finestra@4.2:6.3-7.75x1.0 tapparella #e4e4de; porta@4.25:0-1.85x0.95 #cdc8b8; "
                                "pluviale@3.72:1.45 #4a3a30; finestra@1.9:6.35-7.75x1.1",
                    "fronte": "finestra@1.1+2.9*6:3.2-4.55x0.75; finestra@1.1+2.9*6:6.3-7.65x0.75; vetrina@1.6+3.1*3:0-2.45x2.1; pluviale@5.5 #4a3a30"}}]},
        "nuovo/galliana-casa-gialla-basso": {
            "_cosa": "Il corpo di due piani che riempie lo spigolo della casa gialla verso Porta Galliana, con sopra la terrazza dalla ringhiera verde. "
                     "Manca su OpenStreetMap: DA DISEGNARE.",
            "punti": [geo(place) for place in ((-62.8, 410.8), (-60.6, 407.9), corner, low, (-62.8, 410.8))], "building": "yes",
            "case": [{
                "_nota": note + "Terrazza a 5,4 m; la finestra e il pluviale sono visti.",
                "da": geo(corner), "a": geo(low), "profonda": 4, "fianchi": "isolato", "gronda": 5.4, "building:levels": 2, "roof:shape": "flat",
                "building:material": "plaster", "building:colour": "#cfc58f", "ringhiera_tetto": "#2f5a46",
                "muri": {"finiture": "#b9b083", "fasce": "3.08-3.14x0.02", "fronte": "finestra@2.0:3.2-4.65x1.1 tapparella #e4e4de; pluviale@3.38:1.7 #4a3a30; "
                         "zona@2.05:0.45-1.7x1.15 intonaco #15392f"}}]},
        "nuovo/galliana-muretto-casa": {
            "_cosa": "Il muretto con la recinzione grigia davanti alla casa gialla, lungo via Bastioni Settentrionali. Posto dall'ortofoto (± 0,3 m); altezza STIMA.",
            "punti": [geo((-58.6, 413.4)), geo((-47.2, 419.3))], "barrier": "wall", "material": "concrete", "colour": "#b9b5ab", "height": 0.45, "width": 0.2, "coping": "no"},
        "nuovo/galliana-recinzione-casa": {
            "_cosa": "La recinzione grigia sul muretto davanti alla casa gialla. STIMA.",
            "punti": [geo((-58.5, 413.25)), geo((-47.1, 419.15))], "barrier": "fence", "fence_type": "railing", "colour": "#8b8f92", "height": 1.45},
        **{f"nuovo/galliana-paletto-{index}": {
            "_cosa": "Un paletto nero lungo il muretto della casa gialla. Visto in un'immagine del sito del Comune; posto STIMA (± 0,7 m).",
            "punti": [geo(np.array([-57.6, 414.7]) + np.array([11.4, 5.9]) * share)], "barrier": "bollard", "bollard:shape": "post", "height": 0.95}
            for index, share in enumerate((0.08, 0.26, 0.44, 0.62, 0.8), 1)}
    }


def main() -> None:
    corrections = json.loads(FILE.read_text())
    ground = Ground()
    entry = corrections.pop(GATE, {})
    rails = [{"linea": [geo(gate(-1.6 + 0.05 * share, 9.25 - 7.7 * share) + ALONG * side) for share in (0.02, 0.98)], "colore": RUST, "cavi": 5}
             for side in (-0.7, 0.7)]
    entry = {
        "_cosa": "Porta Galliana: il muro con l'arco, e l'incavo in cui sta. La linea della mappa è giusta entro mezzo metro; il nodo "
                 "node/6698596207, stesso nome, sta 28 m più a sud-ovest, sul moletto: DA CORREGGERE SU OPENSTREETMAP.",
        "_nota": "Scritto da scripts/porta_galliana.py.",
        "barrier": "no",
        "banchine": ground_of_the_hollow(ground),
        "scale": steps(),
        "pavimenti": floors(ground),
        "ringhiere": rails,
        "muri_antichi": [the_gate(), *the_stumps(), *the_rim(), the_port_wall(), the_garden_wall(), *beside_the_pebbles(), blind_arch()],
    }
    new = {**beside(), **water(), **iron(), **green(), **lights(), **yellow_house()}
    new["way/846773057"] = {
        "punti": cycleway(),
        "_cosa": "Il marciapiede ciclabile di via Bastioni Settentrionali accanto a Porta Galliana: non asfalto rosso ma lo stesso ghiaietto lavato "
                 "chiaro della piattaforma (ortofoto; un'immagine del sito del Comune).",
        "surface": "concrete", "surface:colour": GRAVEL}
    for key in [key for key in corrections if key.startswith("nuovo/galliana-")]:
        del corrections[key]
    corrections[GATE] = entry
    corrections.update(new)
    FILE.write_text(json.dumps(corrections, ensure_ascii=False, indent=2) + "\n")
    print(f"{GATE}: {len(entry['banchine'])} pezzi di suolo, {len(entry['muri_antichi'])} muri antichi; {len(new)} elementi nuovi")


if __name__ == "__main__":
    main()
