#!/usr/bin/env bash
# Guarda la città senza schermo: la esporta, la serve, e salva un'immagine per ogni vista.
#
# Uso:  scripts/guarda.sh <cartella-immagini> "nome:est,nord,bussola,sguardo,altezza" …
#   scripts/guarda.sh target/viste "arco:291,-446,323,18,1.7" "ponte:-316,305,80,-14,2"
# est e nord in metri (li dice `rimini-tools places`), bussola e sguardo in gradi, altezza in metri dal suolo.
# RIUSA=1 non riesporta (i dati non sono cambiati). ZONA="est nord raggio" esporta solo un ritaglio: molto più svelto, ma il
# centro si sposta (docs/STRUMENTI.md §6). CHROME=/usr/bin/google-chrome per usare il Chrome del sistema. PORTA=8766.
# La prima volta:  cd scripts/prove && npm install playwright && npx playwright install chromium
set -euo pipefail
cd "$(dirname "$0")/.."
fuori=$(realpath -m "$1"); shift
mkdir -p "$fuori"
porta=${PORTA:-8766}
mappa=data/osm/centro-storico.osm.json.gz
pagina=target/pagina
if [ -n "${ZONA:-}" ]; then
  # shellcheck disable=SC2086
  python3 scripts/ritaglio.py $ZONA
  mappa=target/ritaglio/osm/centro.osm.json
  pagina=target/ritaglio/web
fi
if [ -z "${RIUSA:-}" ] || [ ! -d "$pagina/dati" ]; then
  rm -rf "$pagina/dati"
  mkdir -p "$pagina"
  cargo run --release -p rimini-tools -- web --file "$mappa" --materials assets/materials --output "$pagina/dati"
fi
cp -r web/app.js web/index.html web/stile.css web/icona.svg web/lib "$pagina/"
python3 -m http.server --directory "$pagina" --bind 127.0.0.1 "$porta" >/dev/null 2>&1 &
servo=$!
trap 'kill $servo 2>/dev/null || true' EXIT
sleep 1
(cd scripts/prove && node viste.js "http://127.0.0.1:$porta/index.html?prova" "$fuori" "$@")
