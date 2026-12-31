#!/usr/bin/env bash
# Installa / aggiorna "Rimini sul web": il centro storico da esplorare nel browser.
# Uso: sudo ./install.sh        (oppure: caricare lo zip in SMonitor, che lancia questo script)
#
# Si entra senza password: è una mappa, non c'è niente di privato. Chi raggiunge la porta la vede.
#
# Da SMonitor:
#   - prima installazione: le porte e l'indirizzo scelti là arrivano in SMONITOR_PORTA (in casa),
#     SMONITOR_PORTA_HTTPS (da fuori, 0 = niente) e SMONITOR_HOST (indirizzo pubblico). SMonitor chiede
#     sempre una password e la passa sull'ingresso: qui non serve e non si legge;
#   - aggiornamento: RIMINI_UNATTENDED=1; la configurazione resta com'è.
# A mano (SSH): nessuna domanda, sceglie da solo una porta libera a partire dalla 8111.
set -euo pipefail
cd "$(dirname "$0")"
[ "$(id -u)" -eq 0 ] || { echo "Lancialo con sudo: sudo ./install.sh"; exit 1; }
T0=$(date +%s); TOT=6
step() { printf '\n[%s/%s] %s  (%ss)\n' "$1" "$TOT" "$2" "$(( $(date +%s) - T0 ))"; }
porta_app() { [[ "${1:-}" =~ ^[0-9]{4,5}$ ]] && [ "$1" -ge 1024 ] && [ "$1" -le 65535 ]; }
in_ascolto() { ss -ltnH "sport = :$1" 2>/dev/null | grep -q .; }
# valore di una chiave del config (ultima riga che la definisce), senza virgolette né commenti
get() { grep -E "^$1[[:space:]]*=" "$CFG" 2>/dev/null | tail -1 | cut -d= -f2- | sed -E 's/[[:space:]]+#.*$//; s/^[[:space:]]*"?//; s/"?[[:space:]]*$//' || true; }

BIN=./rimini-web
chmod +x "$BIN" 2>/dev/null || true
NEWVER=$("$BIN" --version 2>/dev/null | awk '{print $2}') || true
[ -n "$NEWVER" ] || { echo "Il programma non gira su questo sistema (serve Linux x86_64 recente: Ubuntu 22.04 o più nuovo)."; exit 1; }
[ -f web/index.html ] && [ -f web/app.js ] && [ -f web/dati/citta.json ] || { echo "Nel pacchetto manca la pagina (cartella web): zip incompleto?"; exit 1; }
echo "=== Rimini sul web $NEWVER — installazione ==="
CFG=/etc/rimini/config.toml
SHARE=/usr/local/share/rimini

step 1 "Utente di sistema e cartelle"
id rimini >/dev/null 2>&1 || useradd --system --no-create-home --shell /usr/sbin/nologin rimini
install -d -m 755 /etc/rimini "$SHARE"

step 2 "Configurazione"
if [ ! -f "$CFG" ]; then
  # porta in casa: quella scelta in SMonitor, altrimenti la prima libera dalla 8111
  LAN=${SMONITOR_PORTA:-}
  if ! porta_app "$LAN"; then
    LAN=8111
    while in_ascolto "$LAN" && [ "$LAN" -lt 8140 ]; do LAN=$((LAN + 1)); done
  fi
  # da fuori (HTTPS con Caddy): solo se SMonitor dà porta e indirizzo
  PUB=${SMONITOR_PORTA_HTTPS:-0}; porta_app "$PUB" || PUB=0
  HOST=${SMONITOR_HOST:-}; [[ "$HOST" =~ ^[a-z0-9.-]{1,253}$ ]] || HOST=""
  [ -n "$HOST" ] || PUB=0
  TMP=$(mktemp)
  cat > "$TMP" <<CONF
# Rimini sul web: il centro storico da esplorare nel browser.
# Dopo una modifica: sudo systemctl restart rimini   (le porte le cambia anche SMonitor)

# Indirizzo e porta in ascolto (in casa: http://<server>:porta)
bind = "0.0.0.0:$LAN"

# Accesso da fuori in HTTPS (Caddy): indirizzo pubblico, vuoto = solo in casa
public_host = "$HOST"
# Porta HTTPS pubblica, 0 = spento
public_port = $PUB

# Cartella con la pagina e i dati della città
web_dir = "$SHARE/web"
CONF
  install -m 640 -o root -g rimini "$TMP" "$CFG"; rm -f "$TMP"
  NEW=1
  echo "  config creato: $CFG (porta in casa $LAN)"
else
  echo "  config esistente mantenuto"
fi
chown root:rimini "$CFG"; chmod 640 "$CFG"

step 3 "Programma e pagina"
[ -f /usr/local/bin/rimini-web ] && cp -pf /usr/local/bin/rimini-web /usr/local/bin/rimini-web.prev
install -m 755 "$BIN" /usr/local/bin/rimini-web
# la pagina si scambia tutta insieme: mai una città a metà
rm -rf "$SHARE/web.new" "$SHARE/web.prev"
cp -r web "$SHARE/web.new"
chown -R root:root "$SHARE/web.new"; chmod -R a+rX,go-w "$SHARE/web.new"
[ -d "$SHARE/web" ] && mv "$SHARE/web" "$SHARE/web.prev"
mv "$SHARE/web.new" "$SHARE/web"
"$BIN" check-config "$CFG" >/dev/null || { echo "  ERRORE nel config: $CFG"; "$BIN" check-config "$CFG" || true; exit 1; }
echo "  $(/usr/local/bin/rimini-web --version), pagina: $(du -sh "$SHARE/web" | cut -f1)"

step 4 "Servizio"
install -m 644 rimini.service /etc/systemd/system/rimini.service
systemctl daemon-reload
systemctl enable rimini >/dev/null 2>&1 || true
systemctl restart rimini

step 5 "Accesso da fuori (Caddy)"
HOST=$(get public_host); HOST=${HOST#https://}; HOST=${HOST#http://}; HOST=${HOST%/}
PUB=$(get public_port); PUB=${PUB:-0}
LAN=$(get bind | sed -E 's/.*:([0-9]+)$/\1/')
MINE=/etc/caddy/conf.d/rimini.caddy
if ! command -v caddy >/dev/null || [ ! -d /etc/caddy/conf.d ]; then
  echo "  Caddy non c'è (o non usa /etc/caddy/conf.d): solo accesso in casa"
elif [ -z "$HOST" ] || [ "$PUB" = 0 ]; then
  rm -f "$MINE"; echo "  solo accesso in casa (indirizzo pubblico vuoto o porta 0)"
  systemctl reload caddy 2>/dev/null || true
else
  OLD=$(cat "$MINE" 2>/dev/null || true)
  {
    echo "# Rimini sul web. Scritto dall'installazione; le porte le aggiorna SMonitor."
    echo "$HOST:$PUB {"
    echo "	encode zstd gzip"
    echo "	reverse_proxy 127.0.0.1:$LAN"
    echo "}"
  } > "$MINE"
  if caddy validate --config /etc/caddy/Caddyfile --adapter caddyfile >/dev/null 2>&1; then
    systemctl reload caddy 2>/dev/null || systemctl restart caddy 2>/dev/null || true
    echo "  da fuori: https://$HOST:$PUB  (la porta $PUB va inoltrata sul router)"
  else
    echo "  ATTENZIONE: con il sito di Rimini la configurazione di Caddy non è valida: lo tolgo"
    if [ -n "$OLD" ]; then printf '%s\n' "$OLD" > "$MINE"; else rm -f "$MINE"; fi
  fi
fi

step 6 "Verifica"
OK=""
for _ in $(seq 1 20); do
  # deve rispondere proprio Rimini (non un altro servizio sulla stessa porta)
  if curl -fsS "http://127.0.0.1:$LAN/api/version" 2>/dev/null | grep -q '"app":"rimini"'; then OK=1; break; fi
  sleep 1
done
if [ -z "$OK" ]; then
  echo "  Rimini non risponde sulla porta $LAN (o la porta è già di un altro servizio)"
  journalctl -u rimini -n 15 --no-pager 2>/dev/null || true
  if [ -f /usr/local/bin/rimini-web.prev ] && [ -d "$SHARE/web.prev" ]; then
    echo "  torno alla versione precedente"
    install -m 755 /usr/local/bin/rimini-web.prev /usr/local/bin/rimini-web
    rm -rf "$SHARE/web"; mv "$SHARE/web.prev" "$SHARE/web"
    systemctl restart rimini || true
  fi
  exit 1
fi
rm -rf "$SHARE/web.prev"
# fino alla 0.4.0 c'era una password: ora che la versione nuova risponde, le sue righe non servono più
sed -i -E "/^# Password dell'utente admin/d; /^#   rimini-web hash-password/d; /^# Tentativi sbagliati prima/d; /^(password_hash|max_fails|lock_minutes)[[:space:]]*=/d" "$CFG"
echo "  risponde: $(curl -fsS "http://127.0.0.1:$LAN/api/version")"

IP=$(hostname -I 2>/dev/null | awk '{print $1}')
echo
echo "=== Fatto in $(( $(date +%s) - T0 )) secondi ==="
echo "  In casa:   http://${IP:-<server>}:$LAN   (senza password)"
[ -n "$HOST" ] && [ "$PUB" != 0 ] && echo "  Da fuori:  https://$HOST:$PUB"
[ "${NEW:-0}" = 1 ] && echo "  Config: $CFG"
exit 0
