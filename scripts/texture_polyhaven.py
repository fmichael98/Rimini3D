#!/usr/bin/env python3
"""Scarica da Poly Haven i set di texture fotografiche elencati in
assets/materials/elenco.json e li salva in assets/materials/<superficie>/.

Usa solo la libreria standard. Si lancia a mano dalla radice della repo
(`python3 scripts/texture_polyhaven.py`) oppure dal flusso "Texture" di GitHub.

Per scegliere a occhio un materiale prima di metterlo nell'elenco:
`python3 scripts/texture_polyhaven.py --anteprime stone:blocks,ashlar` salva in
assets/materials/_anteprime/stone/ il colore dei dodici più scaricati che
hanno quelle parole nel nome, nelle etichette o nelle categorie.

Per ogni superficie prova i candidati nell'ordine e prende il primo che esiste
e ha le mappe che servono: colore, rilievo (normale OpenGL) e la mappa unica
occlusione/ruvidezza/metallo ("arm"), oppure la sola ruvidezza. Accanto ai file
scrive `fonte.json`: da dove vengono, di chi sono, quanti metri coprono.

I materiali di Poly Haven sono CC0 (pubblico dominio); le regole dell'API
chiedono soltanto uno User-Agent che dica chi siamo.
"""

import hashlib
import json
import pathlib
import sys
import time
import urllib.error
import urllib.request

ROOT = pathlib.Path(__file__).resolve().parent.parent
MATERIALS = ROOT / "assets" / "materials"
LIST = MATERIALS / "elenco.json"
API = "https://api.polyhaven.com"
USER_AGENT = "rimini-game/0.1 (+https://github.com/fmichael98/Rimini3D)"
PAUSE = 0.4
# Our name for a map -> the names Poly Haven gives it.
COLOUR = ["Diffuse", "diff", "Color", "col"]
NORMAL = ["nor_gl"]
ARM = ["arm"]
ROUGH = ["Rough", "rough"]


def fetch(url: str) -> bytes:
    time.sleep(PAUSE)
    request = urllib.request.Request(url, headers={"User-Agent": USER_AGENT})
    with urllib.request.urlopen(request, timeout=120) as answer:
        return answer.read()


def fetch_json(url: str):
    try:
        return json.loads(fetch(url))
    except urllib.error.HTTPError as error:
        if error.code == 404:
            return None
        raise


def pick(files: dict, names: list, resolution: str):
    """The jpg of a map at a resolution: (url, md5, size), or None."""
    for name in names:
        found = files.get(name, {}).get(resolution, {}).get("jpg")
        if found and "url" in found:
            return found["url"], found.get("md5"), found.get("size")
    return None


def save(folder: pathlib.Path, name: str, found) -> int:
    url, md5, _ = found
    data = fetch(url)
    if md5 and hashlib.md5(data).hexdigest() != md5:
        raise SystemExit(f"{url}: il file arrivato non è quello promesso")
    (folder / name).write_bytes(data)
    return len(data)


def previews(requests: list, how_many: int) -> None:
    """Saves the colour map of the most downloaded textures matching some
    words, to choose among them by eye: `stone:blocks,ashlar` looks for
    textures with "blocks" or "ashlar" in their name, tags or categories and
    puts them in assets/materials/_anteprime/stone/."""
    catalogue = fetch_json(f"{API}/assets?type=textures") or {}
    for request in requests:
        surface, _, words = request.partition(":")
        words = [word.strip().lower() for word in words.split(",") if word.strip()]
        found = []
        for slug, info in catalogue.items():
            hay = " ".join([slug, info.get("name", ""), *info.get("tags", []), *info.get("categories", [])]).lower()
            if any(word in hay for word in words):
                found.append((info.get("download_count", 0), slug, info))
        found.sort(reverse=True)
        folder = MATERIALS / "_anteprime" / surface
        folder.mkdir(parents=True, exist_ok=True)
        index = {}
        for downloads, slug, info in found[:how_many]:
            files = fetch_json(f"{API}/files/{slug}") or {}
            colour = pick(files, COLOUR, "1k")
            if not colour:
                continue
            save(folder, f"{slug}.jpg", colour)
            dimensions = info.get("dimensions") or []
            index[slug] = {
                "nome": info.get("name", slug),
                "scaricamenti": downloads,
                "lato_metri": round(dimensions[0] / 1000.0, 3) if dimensions else None,
                "categorie": info.get("categories", []),
                "mappe": sorted(files),
            }
            print(f"{surface}: {slug} ({downloads})", flush=True)
        (folder / "indice.json").write_text(json.dumps(index, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")


def main() -> None:
    if len(sys.argv) > 2 and sys.argv[1] == "--anteprime":
        previews(sys.argv[2:], 12)
        return
    wanted = json.loads(LIST.read_text(encoding="utf-8"))
    default = wanted.get("risoluzione", "1k")
    missing = []
    total = 0
    for surface, entry in wanted["superfici"].items():
        resolution = entry.get("risoluzione", default)
        for slug in entry["candidati"]:
            files = fetch_json(f"{API}/files/{slug}")
            if not files:
                print(f"{surface}: {slug} non esiste", flush=True)
                continue
            colour, normal = pick(files, COLOUR, resolution), pick(files, NORMAL, resolution)
            arm, rough = pick(files, ARM, resolution), pick(files, ROUGH, resolution)
            if not (colour and normal and (arm or rough)):
                print(f"{surface}: a {slug} mancano delle mappe ({', '.join(files)})", flush=True)
                continue
            info = fetch_json(f"{API}/info/{slug}") or {}
            folder = MATERIALS / surface
            folder.mkdir(parents=True, exist_ok=True)
            for old in folder.glob("*.jpg"):
                old.unlink()
            sizes = {"colore.jpg": save(folder, "colore.jpg", colour), "normale.jpg": save(folder, "normale.jpg", normal)}
            if arm:
                sizes["arm.jpg"] = save(folder, "arm.jpg", arm)
            else:
                sizes["ruvidezza.jpg"] = save(folder, "ruvidezza.jpg", rough)
            dimensions = info.get("dimensions") or []
            source = {
                "superficie": surface,
                "id": slug,
                "nome": info.get("name", slug),
                "autori": sorted((info.get("authors") or {}).keys()),
                "licenza": "CC0 1.0 (pubblico dominio)",
                "pagina": f"https://polyhaven.com/a/{slug}",
                # Poly Haven gives the size of the scanned patch in millimetres.
                "lato_metri": round(dimensions[0] / 1000.0, 3) if dimensions else None,
                "risoluzione": resolution,
                "file": sizes,
            }
            if "tinta" in entry:
                # What the colour is multiplied by (red, green, blue) when the game reads the set.
                source["tinta"] = entry["tinta"]
            (folder / "fonte.json").write_text(json.dumps(source, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
            weight = sum(sizes.values())
            total += weight
            print(f"{surface}: {slug} ({source['nome']}), {source['lato_metri']} m, {weight // 1024} kB", flush=True)
            break
        else:
            missing.append(surface)
    print(f"in tutto {total // 1024} kB")
    if missing:
        sys.exit(f"nessun candidato valido per: {', '.join(missing)}")


if __name__ == "__main__":
    main()
