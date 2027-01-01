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
  # se il foglio delle versioni non torna (dopo averle cambiate) npm lo rifà, e si porta nella repo
  npm ci --no-audit --no-fund || npm install --no-audit --no-fund
  cp package-lock.json "$RADICE/esito/"
}
apri() { rm -rf /tmp/pacchetto && mkdir /tmp/pacchetto && unzip -q "$1" -d /tmp/pacchetto && cd /tmp/pacchetto/*/; }
# come SMonitor la prima volta: password due volte sull'ingresso, porta scelta da lui. È una parola di prova.
prima_volta() { printf '%s\n%s\n' "$PAROLA" "$PAROLA" | sudo SMONITOR_PORTA=8119 SMONITOR_PORTA_HTTPS=0 ./install.sh; }
# e come SMonitor quando si carica uno zip nuovo
aggiorna() { sudo ARIMINUM_UNATTENDED=1 ./install.sh </dev/null; }
installa() {
  local zip; zip=$(realpath fatto/ariminum-v*.zip)
  apri "$zip"; prima_volta; sudo ls -la /var/lib/ariminum; sudo ./disinstalla.sh
  if [ -e /var/lib/ariminum ] || [ -e /etc/ariminum ]; then echo "disinstalla.sh lascia qualcosa"; return 1; fi
  # poi sopra una 0.1.0 vera, se c'è ancora: password sola, niente pannello
  cd "$RADICE"
  if git fetch -q --depth 1 origin 599d583726fffa384d56a6b8111af7554f024600; then
    mkdir -p /tmp/vecchia && git archive FETCH_HEAD | tar x -C /tmp/vecchia
    cat /tmp/vecchia/ariminum.zip.* > /tmp/vecchia/0.1.0.zip
    (cd /tmp/vecchia && sha256sum 0.1.0.zip | grep -q "$(cut -d' ' -f1 SHA256SUMS)")
    apri /tmp/vecchia/0.1.0.zip; prima_volta
    grep -q '"version":"0.1.0"' <(curl -sS http://127.0.0.1:8119/api/version) && echo "c'è la 0.1.0"
    sudo cp /etc/ariminum/config.toml /tmp/prima.toml
    apri "$zip"; aggiorna
    sudo cmp /tmp/prima.toml /etc/ariminum/config.toml && echo "l'aggiornamento dalla 0.1.0 ha conservato la configurazione"
  else
    echo "la 0.1.0 non c'è più: prima installazione"; apri "$zip"; prima_volta
  fi
  sudo ls -la /var/lib/ariminum
  if sudo grep -rq "$PAROLA" /etc/ariminum /var/lib/ariminum; then echo "c'è la password in chiaro"; return 1; fi
  curl -sS -D - -o /dev/null http://127.0.0.1:8119/accesso
}
# Quanto costa preparare una mappa: secondi e picco di memoria, con priorità bassa come nel server.
misura() {
  local pacchetto=$1 nome=$2
  rm -rf /tmp/misura && /usr/bin/time -f "$nome: %e s, %U s di processore, picco %M KB" nice -n 19 "$(ls -d /tmp/pacchetto/*/cuoci)" "$pacchetto" /tmp/misura | tail -2
  du -sm /tmp/misura
}
misure() {
  nproc; free -m | head -2; ls -l mappa-nuova
  misura mappa-nuova/rimini-mappa.zip "mappa intera"
  # una finta Rimini larga (il centro tre volte), con lo strumento del ramo 34-prove-lavoro
  if [ -n "${LARGA:-}" ]; then
    git fetch -q --depth 1 origin 34-prove-lavoro && git show FETCH_HEAD:.prove/finta_larga.py > /tmp/larga.py
    pip install -q numpy; mkdir -p /tmp/intera && unzip -q mappa-nuova/rimini-mappa.zip -d /tmp/intera
    python3 /tmp/larga.py /tmp/intera/rimini-mappa /tmp/larga
    python3 - <<'PY'
import hashlib, json, os
cartella = "/tmp/larga"
foglio = json.load(open("/tmp/intera/rimini-mappa/pacchetto.json"))
for riga in foglio["file"]:
    percorso = os.path.join(cartella, riga["nome"])
    if os.path.exists(percorso):
        testo = open(percorso, "rb").read()
        riga["byte"], riga["sha256"] = len(testo), hashlib.sha256(testo).hexdigest()
json.dump(foglio, open(os.path.join(cartella, "pacchetto.json"), "w"))
PY
    ls -lS /tmp/larga | head -5
    misura /tmp/larga "finta Rimini larga"
  fi
}
guida() {
  mkdir -p /tmp/guida && cp lite/prova/*.mjs /tmp/guida/
  # le mappe da caricare: come si scarica da GitHub (uno zip nello zip), una rovinata a metà, e uno zip d'altro
  (cd mappa-nuova && zip -q -0 /tmp/guida/da-github.zip rimini-mappa.zip rimini-mappa.zip.sha256)
  python3 - <<'PY'
testo = bytearray(open("mappa-nuova/rimini-mappa.zip", "rb").read())
mezzo = len(testo) // 2
testo[mezzo:mezzo + 4000] = bytes(4000)
open("/tmp/guida/rovinata.zip", "wb").write(testo)
PY
  zip -q -j /tmp/guida/altro.zip README.md
  cd /tmp/guida
  npm init -y > /dev/null && npm install --no-audit --no-fund playwright-core@1 > /dev/null
  npx playwright-core install --with-deps chromium-headless-shell > /dev/null
  # dall'indirizzo di casa, senza HTTPS: come si entra davvero
  export URL; URL="http://$(hostname -I | awk '{print $1}'):8119"; export OUT="$RADICE/esito/schermate"
  node prova.mjs
  node pannello.mjs
}
# Un aggiornamento del gioco lascia la mappa caricata, e chi c'è.
resta() {
  apri "$(realpath fatto/ariminum-v*.zip)"; aggiorna
  sudo cat /var/lib/ariminum/mappe.json; sudo ls /var/lib/ariminum/mappe
  sudo python3 - <<'PY'
import json
mappe, utenti = (json.load(open(f"/var/lib/ariminum/{nome}.json")) for nome in ("mappe", "utenti"))
assert mappe["in_uso"] != "gioco", "la mappa caricata non è più in uso"
assert len(utenti) == 2, utenti
PY
}
export PAROLA="parola-di-prova-$RANDOM$RANDOM"
step attrezzi attrezzi
step pacchetto lite/pacchetto.sh mappa fatto
step installa installa
step misure misure
step guida guida
step resta resta
fine 0
