#!/usr/bin/env bash
# Tutto il pacchetto come lo fa chi pubblica; poi lo si installa come farebbe SMonitor e lo si apre con un browser vero.
# Un passo dopo l'altro, ognuno col suo registro in esito/; in fatto/ ciò che si porta a casa. Serve una macchina da
# buttare (GitHub Actions): installa un servizio di sistema.
set -uo pipefail
mkdir -p esito/schermate fatto
RADICE=$PWD
fine() {
  ls -lS fatto/dati > esito/dati-elenco.txt 2>/dev/null
  sudo journalctl -u ariminum --no-pager 2>/dev/null | tail -40 > esito/servizio.txt
  exit "$1"
}
# Ogni passo in una sua shell che si ferma al primo errore. Non va messo in un «if» o dopo «&&»: bash non si fermerebbe.
step() {
  local n=$1 t0=$SECONDS rc; shift
  echo "== $n"
  ( set -e; "$@" ) > "esito/$n.txt" 2>&1
  rc=$?
  if [ $rc = 0 ]; then echo "ok $((SECONDS - t0)) s" > "esito/$n.ok"; else echo "FALLITO $n"; tail -60 "esito/$n.txt"; fine 1; fi
}
attrezzi() {
  local v; v=$(grep -A1 'name = "wasm-bindgen"' Cargo.lock | grep version | cut -d'"' -f2)
  [ "$(wasm-bindgen --version 2>/dev/null)" = "wasm-bindgen $v" ] || cargo install wasm-bindgen-cli --version "$v" --locked
  cd lite/pagina
  # senza foglio delle versioni (la prima volta, o dopo averle cambiate) npm lo fa, e si porta nella repo
  if [ -f package-lock.json ]; then npm ci --no-audit --no-fund; else npm install --no-audit --no-fund; fi
  cp package-lock.json "$RADICE/esito/"
}
installa() {
  local v zip; zip=$(ls fatto/ariminum-v*.zip); v=$(basename "$zip" .zip)
  rm -rf /tmp/pacchetto && mkdir /tmp/pacchetto && unzip -q "$zip" -d /tmp/pacchetto
  cd "/tmp/pacchetto/$v"
  # come SMonitor la prima volta: password due volte sull'ingresso, porta scelta da lui. È una parola di prova.
  printf '%s\n%s\n' "$PAROLA" "$PAROLA" | sudo SMONITOR_PORTA=8119 SMONITOR_PORTA_HTTPS=0 ./install.sh
  sudo cp /etc/ariminum/config.toml /tmp/prima.toml
  # e come SMonitor quando si carica uno zip nuovo
  sudo ARIMINUM_UNATTENDED=1 ./install.sh </dev/null
  sudo cmp /tmp/prima.toml /etc/ariminum/config.toml
  echo "l'aggiornamento ha conservato la configurazione"
  if sudo grep -q "$PAROLA" /etc/ariminum/config.toml; then echo "nel config c'è la password in chiaro"; return 1; fi
  curl -sS -D - -o /dev/null http://127.0.0.1:8119/accesso
  du -sm /usr/local/share/ariminum/web
}
guida() {
  mkdir -p /tmp/guida && cp lite/prova/prova.mjs /tmp/guida/ && cd /tmp/guida
  npm init -y > /dev/null && npm install --no-audit --no-fund playwright-core@1 > /dev/null
  npx playwright-core install --with-deps chromium-headless-shell > /dev/null
  # dall'indirizzo di casa, senza HTTPS: come si entra davvero
  URL="http://$(hostname -I | awk '{print $1}'):8119" OUT="$RADICE/esito/schermate" node prova.mjs
}
export PAROLA="parola-di-prova-$RANDOM$RANDOM"
step attrezzi attrezzi
step pacchetto lite/pacchetto.sh mappa fatto
step installa installa
step guida guida
fine 0
