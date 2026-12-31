#!/usr/bin/env bash
# Toglie "Rimini sul web" dal server: servizio, programma, pagina, config, sito di Caddy, utente.
# Uso: sudo ./disinstalla.sh     (SMonitor non lo lancia mai da solo)
set -uo pipefail
[ "$(id -u)" -eq 0 ] || { echo "Lancialo con sudo: sudo ./disinstalla.sh"; exit 1; }
systemctl disable --now rimini 2>/dev/null || true
rm -f /etc/systemd/system/rimini.service
systemctl daemon-reload
rm -f /usr/local/bin/rimini-web /usr/local/bin/rimini-web.prev
rm -rf /usr/local/share/rimini /etc/rimini
if [ -f /etc/caddy/conf.d/rimini.caddy ]; then
  rm -f /etc/caddy/conf.d/rimini.caddy
  systemctl reload caddy 2>/dev/null || true
fi
id rimini >/dev/null 2>&1 && userdel rimini 2>/dev/null || true
echo "Rimini sul web non c'è più. In SMonitor, toglila dai servizi."
