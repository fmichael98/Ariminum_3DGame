#!/usr/bin/env bash
# Toglie "Ariminum" dal server: servizio, programma, pagina, config, utenti, mappe caricate, sito di Caddy, utente.
# Uso: sudo ./disinstalla.sh     (SMonitor non lo lancia mai da solo)
set -uo pipefail
[ "$(id -u)" -eq 0 ] || { echo "Lancialo con sudo: sudo ./disinstalla.sh"; exit 1; }
systemctl disable --now ariminum 2>/dev/null || true
rm -f /etc/systemd/system/ariminum.service
systemctl daemon-reload
rm -f /usr/local/bin/ariminum /usr/local/bin/ariminum.prev
rm -rf /usr/local/share/ariminum /usr/local/lib/ariminum /etc/ariminum /var/lib/ariminum
if [ -f /etc/caddy/conf.d/ariminum.caddy ]; then
  rm -f /etc/caddy/conf.d/ariminum.caddy
  systemctl reload caddy 2>/dev/null || true
fi
id ariminum >/dev/null 2>&1 && userdel ariminum 2>/dev/null || true
echo "Ariminum non c'è più. In SMonitor, toglila dai servizi."
