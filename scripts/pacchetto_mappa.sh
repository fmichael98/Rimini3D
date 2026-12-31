#!/usr/bin/env bash
# Prepara il pacchetto della mappa per un altro programma (docs/PACCHETTO.md): la cartella e lo zip.
#
# Uso (dalla radice della repo):  scripts/pacchetto_mappa.sh [--leggera] [cartella-di-uscita]
# Serve: Rust (la toolchain della repo) e zip. Niente rete: i dati sono già nella repo.
# Non cancella e non sovrascrive niente: se il pacchetto c'è già, si ferma.
set -euo pipefail
cd "$(dirname "$0")/.."
NOME=rimini-mappa
OPZIONI=()
if [ "${1:-}" = --leggera ]; then
  shift
  NOME=rimini-mappa-leggera
  OPZIONI=(--detail light --textures 512)
fi
OUT=$(realpath -m "${1:-dist}")
if [ -e "$OUT/$NOME" ] || [ -e "$OUT/$NOME.zip" ]; then
  echo "c'è già un pacchetto in $OUT: spostalo, o scegli un'altra cartella"
  exit 1
fi
TARGET=$(cargo metadata --no-deps --format-version 1 | python3 -c 'import json,sys; print(json.load(sys.stdin)["target_directory"])')
COMMIT=$(git rev-parse --short HEAD)
[ -z "$(git status --porcelain --untracked-files=no)" ] || COMMIT="$COMMIT con modifiche"

cargo build --release --locked -p rimini-tools
mkdir -p "$OUT"
"$TARGET/release/rimini-tools" pack --file data/osm/centro-storico.osm.json.gz --materials assets/materials \
  --output "$OUT/$NOME" --commit "$COMMIT" --date "$(date -u +%F)" "${OPZIONI[@]}"
(cd "$OUT" && zip -q -r -X -9 "$NOME.zip" "$NOME" && sha256sum "$NOME.zip" > "$NOME.zip.sha256")
echo "fatto: $OUT/$NOME.zip ($(du -h "$OUT/$NOME.zip" | cut -f1))"
