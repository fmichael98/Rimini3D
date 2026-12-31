#!/usr/bin/env bash
# Prepara lo zip di "Rimini sul web" da caricare in SMonitor (o da installare a mano):
# il piccolo server, la pagina, la città esportata, gli script di installazione.
#
# Uso (dalla radice della repo, su Linux x86_64):  scripts/pacchetto_web.sh [cartella-di-uscita]
# Serve: Rust (la toolchain della repo) e zip. Niente rete: i dati sono già nella repo.
set -euo pipefail
cd "$(dirname "$0")/.."
OUT=$(realpath -m "${1:-dist}")
VERSIONE=$(cargo metadata --no-deps --format-version 1 | python3 -c 'import json,sys; print(next(p["version"] for p in json.load(sys.stdin)["packages"] if p["name"] == "rimini-web"))')
TARGET=$(cargo metadata --no-deps --format-version 1 | python3 -c 'import json,sys; print(json.load(sys.stdin)["target_directory"])')
NOME=rimini-v$VERSIONE

echo "== programmi =="
cargo build --profile dist -p rimini-web -p rimini-tools

echo "== città =="
rm -rf web/dati
"$TARGET/dist/rimini-tools" web --file data/osm/centro-storico.osm.json.gz --materials assets/materials --output web/dati

echo "== pacchetto =="
LAVORO=$(mktemp -d)
trap 'rm -rf "$LAVORO"' EXIT
mkdir -p "$LAVORO/$NOME"
cp packaging/web/install.sh packaging/web/disinstalla.sh packaging/web/rimini.service packaging/web/smonitor.toml packaging/web/LEGGIMI.txt "$LAVORO/$NOME/"
cp "$TARGET/dist/rimini-web" "$LAVORO/$NOME/rimini-web"
cp -r web "$LAVORO/$NOME/web"
# il programma deve dire la versione del pacchetto: è quella che SMonitor mostra
[ "$("$LAVORO/$NOME/rimini-web" --version)" = "rimini-web $VERSIONE" ] || { echo "il programma non è la versione $VERSIONE"; exit 1; }
chmod 755 "$LAVORO/$NOME/install.sh" "$LAVORO/$NOME/disinstalla.sh" "$LAVORO/$NOME/rimini-web"
mkdir -p "$OUT"
rm -f "$OUT/$NOME.zip"
# le immagini e la città sono già compresse: zip non ci riprova (-n), il resto sì
(cd "$LAVORO" && zip -q -r -X -n .jpg:.bin "$OUT/$NOME.zip" "$NOME")
echo "fatto: $OUT/$NOME.zip ($(du -h "$OUT/$NOME.zip" | cut -f1))"
