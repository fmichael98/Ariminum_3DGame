#!/usr/bin/env bash
# Installa / aggiorna Ariminum lite: il gioco nel browser.
# Uso: sudo ./install.sh        (oppure: caricare lo zip in SMonitor, che lancia questo script)
#
# La password scelta qui è quella dell'utente «admin», che dal pannello crea gli altri. Se ne tiene l'impronta, mai la
# password.
#
# Da SMonitor:
#   - prima installazione: la password arriva due volte sull'ingresso; le porte e l'indirizzo scelti là arrivano in
#     SMONITOR_PORTA (in casa), SMONITOR_PORTA_HTTPS (da fuori, 0 = niente) e SMONITOR_HOST (indirizzo pubblico);
#   - aggiornamento: ARIMINUM_UNATTENDED=1, nessuna domanda; configurazione, utenti e mappe caricate restano come sono.
#     Dalla 0.1.0, che aveva una password sola: quella diventa la password di «admin».
# A mano (SSH): chiede la password e sceglie da solo una porta libera a partire dalla 8118.
set -euo pipefail
cd "$(dirname "$0")"
[ "$(id -u)" -eq 0 ] || { echo "Lancialo con sudo: sudo ./install.sh"; exit 1; }
T0=$(date +%s); TOT=6
step() { printf '\n[%s/%s] %s  (%ss)\n' "$1" "$TOT" "$2" "$(( $(date +%s) - T0 ))"; }
porta_app() { [[ "${1:-}" =~ ^[0-9]{4,5}$ ]] && [ "$1" -ge 1024 ] && [ "$1" -le 65535 ]; }
in_ascolto() { ss -ltnH "sport = :$1" 2>/dev/null | grep -q .; }
# valore di una chiave del config (ultima riga che la definisce), senza virgolette né commenti
get() { grep -E "^$1[[:space:]]*=" "$CFG" 2>/dev/null | tail -1 | cut -d= -f2- | sed -E 's/[[:space:]]+#.*$//; s/^[[:space:]]*"?//; s/"?[[:space:]]*$//' || true; }

BIN=./ariminum
chmod +x "$BIN" ./cuoci 2>/dev/null || true
NEWVER=$("$BIN" --version 2>/dev/null | awk '{print $2}') || true
[ -n "$NEWVER" ] || { echo "Il programma non gira su questo sistema (serve Linux x86_64 recente: Ubuntu 22.04 o più nuovo)."; exit 1; }
[ -f web/index.html.gz ] && [ -f web/admin.html.gz ] && [ -f web/dati/citta.json.gz ] && [ -f cuoci ] || { echo "Nel pacchetto manca qualcosa (la cartella web, o cuoci): zip incompleto?"; exit 1; }
echo "=== Ariminum $NEWVER — installazione ==="
CFG=/etc/ariminum/config.toml
SHARE=/usr/local/share/ariminum
LIB=/usr/local/lib/ariminum
UNIT=/etc/systemd/system/ariminum.service

step 1 "Utente di sistema e cartelle"
id ariminum >/dev/null 2>&1 || useradd --system --no-create-home --shell /usr/sbin/nologin ariminum
install -d -m 755 /etc/ariminum "$SHARE" "$LIB"

step 2 "Configurazione"
if [ ! -f "$CFG" ]; then
  [ "${ARIMINUM_UNATTENDED:-0}" = 1 ] && { echo "  manca $CFG: la prima installazione va fatta con la password (da SMonitor: «Nuova app», o da SSH)"; exit 1; }
  while :; do
    read -rsp "Password di «admin» (almeno 8 caratteri): " PW || PW=""; [ -t 0 ] && echo
    read -rsp "Ripetila: " PW2 || PW2=""; [ -t 0 ] && echo
    [ "$PW" = "$PW2" ] && [ ${#PW} -ge 8 ] && break
    # senza tastiera (password passata da SMonitor) non c'è nessuno a cui richiederla
    [ -t 0 ] || { echo "  password mancante, diversa nelle due righe o più corta di 8 caratteri"; exit 1; }
    echo "  Non coincidono, o è troppo corta: riprova."
  done
  HASH=$(printf '%s\n' "$PW" | "$BIN" hash-password | grep '^password_hash' | cut -d'"' -f2) || HASH=""
  unset PW PW2
  [ -n "$HASH" ] || { echo "  non sono riuscito a preparare la password"; exit 1; }
  # porta in casa: quella scelta in SMonitor, altrimenti la prima libera dalla 8118
  LAN=${SMONITOR_PORTA:-}
  if ! porta_app "$LAN"; then
    LAN=8118
    while in_ascolto "$LAN" && [ "$LAN" -lt 8150 ]; do LAN=$((LAN + 1)); done
  fi
  # da fuori (HTTPS con Caddy): solo se SMonitor dà porta e indirizzo
  PUB=${SMONITOR_PORTA_HTTPS:-0}; porta_app "$PUB" || PUB=0
  HOST=${SMONITOR_HOST:-}; [[ "$HOST" =~ ^[a-z0-9.-]{1,253}$ ]] || HOST=""
  [ -n "$HOST" ] || PUB=0
  TMP=$(mktemp)
  cat > "$TMP" <<CONF
# Ariminum lite: il gioco nel browser.
# Dopo una modifica: sudo systemctl restart ariminum   (le porte le cambia anche SMonitor)

# Indirizzo e porta in ascolto (in casa: http://<server>:porta)
bind = "0.0.0.0:$LAN"

# Accesso da fuori in HTTPS (Caddy): indirizzo pubblico, vuoto = solo in casa
public_host = "$HOST"
# Porta HTTPS pubblica, 0 = spento
public_port = $PUB

# Cartella con la pagina e i dati della città
web_dir = "$SHARE/web"

# Utenti e mappe caricate
data_dir = "/var/lib/ariminum"

# Impronta della prima password di «admin»: serve solo al primo avvio, poi le password sono in data_dir.
# Dimenticata: sudo systemctl stop ariminum && sudo -u ariminum ariminum new-password admin && sudo systemctl start ariminum
password_hash = "$HASH"
# Per quanti giorni si resta dentro
session_days = 30
# Tentativi sbagliati prima di dover aspettare (per indirizzo), e minuti di attesa
max_fails = 5
lock_minutes = 15

# Da dove SMonitor prende gli aggiornamenti: lo legge alla prima installazione, il gioco non lo usa.
github_repo = "fmichael98/Ariminum_3DGame"
CONF
  install -m 640 -o root -g ariminum "$TMP" "$CFG"; rm -f "$TMP"
  NEW=1
  echo "  config creato: $CFG (porta in casa $LAN)"
else
  echo "  config esistente mantenuto"
fi
chown root:ariminum "$CFG"; chmod 640 "$CFG"

step 3 "Programma e pagina"
[ -f /usr/local/bin/ariminum ] && cp -pf /usr/local/bin/ariminum /usr/local/bin/ariminum.prev
install -m 755 "$BIN" /usr/local/bin/ariminum
[ -f "$LIB/cuoci" ] && cp -pf "$LIB/cuoci" "$LIB/cuoci.prev"
install -m 755 cuoci "$LIB/cuoci"
# la pagina si scambia tutta insieme: mai una città a metà
rm -rf "$SHARE/web.new" "$SHARE/web.prev"
cp -r web "$SHARE/web.new"
chown -R root:root "$SHARE/web.new"; chmod -R a+rX,go-w "$SHARE/web.new"
# il gioco per Windows da scaricare, se in questo zip c'è: se no resta quello di prima
if [ -f windows/gioco.zip ] && [ -f windows/gioco.json ]; then
  rm -rf "$SHARE/windows.new"; cp -r windows "$SHARE/windows.new"
  chown -R root:root "$SHARE/windows.new"; chmod -R a+rX,go-w "$SHARE/windows.new"
  rm -rf "$SHARE/windows"; mv "$SHARE/windows.new" "$SHARE/windows"
fi
[ -d "$SHARE/web" ] && mv "$SHARE/web" "$SHARE/web.prev"
mv "$SHARE/web.new" "$SHARE/web"
"$BIN" check-config "$CFG" >/dev/null || { echo "  ERRORE nel config: $CFG"; "$BIN" check-config "$CFG" || true; exit 1; }
echo "  $(/usr/local/bin/ariminum --version), pagina: $(du -sh "$SHARE/web" | cut -f1)"

step 4 "Servizio"
[ -f "$UNIT" ] && cp -pf "$UNIT" "$SHARE/ariminum.service.prev"
install -m 644 ariminum.service "$UNIT"
systemctl daemon-reload
systemctl enable ariminum >/dev/null 2>&1 || true
systemctl restart ariminum

step 5 "Accesso da fuori (Caddy)"
HOST=$(get public_host); HOST=${HOST#https://}; HOST=${HOST#http://}; HOST=${HOST%/}
PUB=$(get public_port); PUB=${PUB:-0}
LAN=$(get bind | sed -E 's/.*:([0-9]+)$/\1/')
MINE=/etc/caddy/conf.d/ariminum.caddy
if ! command -v caddy >/dev/null || [ ! -d /etc/caddy/conf.d ]; then
  echo "  Caddy non c'è (o non usa /etc/caddy/conf.d): solo accesso in casa"
elif [ -z "$HOST" ] || [ "$PUB" = 0 ]; then
  rm -f "$MINE"; echo "  solo accesso in casa (indirizzo pubblico vuoto o porta 0)"
  systemctl reload caddy 2>/dev/null || true
else
  OLD=$(cat "$MINE" 2>/dev/null || true)
  {
    echo "# Ariminum. Scritto dall'installazione; le porte le aggiorna SMonitor."
    echo "$HOST:$PUB {"
    echo "	encode zstd gzip"
    echo "	reverse_proxy 127.0.0.1:$LAN"
    echo "}"
  } > "$MINE"
  if caddy validate --config /etc/caddy/Caddyfile --adapter caddyfile >/dev/null 2>&1; then
    systemctl reload caddy 2>/dev/null || systemctl restart caddy 2>/dev/null || true
    echo "  da fuori: https://$HOST:$PUB  (la porta $PUB va inoltrata sul router)"
  else
    echo "  ATTENZIONE: con il sito di Ariminum la configurazione di Caddy non è valida: lo tolgo"
    if [ -n "$OLD" ]; then printf '%s\n' "$OLD" > "$MINE"; else rm -f "$MINE"; fi
  fi
fi

step 6 "Verifica"
OK=""
for _ in $(seq 1 20); do
  # deve rispondere proprio Ariminum (non un altro servizio sulla stessa porta)
  if curl -fsS "http://127.0.0.1:$LAN/api/version" 2>/dev/null | grep -q '"app":"ariminum"'; then OK=1; break; fi
  sleep 1
done
if [ -z "$OK" ]; then
  echo "  Ariminum non risponde sulla porta $LAN (o la porta è già di un altro servizio)"
  journalctl -u ariminum -n 15 --no-pager 2>/dev/null || true
  if [ -f /usr/local/bin/ariminum.prev ] && [ -d "$SHARE/web.prev" ]; then
    echo "  torno alla versione precedente"
    install -m 755 /usr/local/bin/ariminum.prev /usr/local/bin/ariminum
    rm -rf "$SHARE/web"; mv "$SHARE/web.prev" "$SHARE/web"
    [ -f "$LIB/cuoci.prev" ] && mv -f "$LIB/cuoci.prev" "$LIB/cuoci"
    [ -f "$SHARE/ariminum.service.prev" ] && mv -f "$SHARE/ariminum.service.prev" "$UNIT" && systemctl daemon-reload
    systemctl restart ariminum || true
  fi
  exit 1
fi
rm -rf "$SHARE/web.prev" "$SHARE/ariminum.service.prev" "$LIB/cuoci.prev"
echo "  risponde: $(curl -fsS "http://127.0.0.1:$LAN/api/version")"

IP=$(hostname -I 2>/dev/null | awk '{print $1}')
echo
echo "=== Fatto in $(( $(date +%s) - T0 )) secondi ==="
echo "  In casa:   http://${IP:-<server>}:$LAN"
[ -n "$HOST" ] && [ "$PUB" != 0 ] && echo "  Da fuori:  https://$HOST:$PUB"
echo "  Si entra come «admin»; gli altri utenti e la mappa si gestiscono da /admin"
[ "${NEW:-0}" = 1 ] && echo "  Config: $CFG · utenti e mappe: /var/lib/ariminum"
exit 0
