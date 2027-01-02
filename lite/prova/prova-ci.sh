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
# uno zip di prima, dai rami in cui erano tornate le prove di allora: COMMIT VERSIONE
di_prima() {
  git fetch -q --depth 1 origin "$1" && mkdir -p "/tmp/zip-$2" && git archive FETCH_HEAD | tar x -C "/tmp/zip-$2"
  cat "/tmp/zip-$2"/ariminum.zip.* > "/tmp/$2.zip"
  sha256sum "/tmp/$2.zip" | grep -q "$(cut -d' ' -f1 "/tmp/zip-$2/SHA256SUMS")"
}
SITO=http://127.0.0.1:8119
entra() { curl -sS -o /dev/null -c "/tmp/$1.biscotti" --data-urlencode "nome=$1" --data-urlencode "password=$2" $SITO/accesso; }
chiedi() { curl -sS -b "/tmp/$1.biscotti" -H 'X-Ariminum: 1' "${@:3}" "$SITO$2"; }
# Chi ha la 0.2.0 con un utente e una mappa sua, e aggiorna: ritrova tutto, senza rifare niente.
da_020() {
  di_prima 7909159f3e927192186a8075dc3719aeb87f906d 0.2.0
  apri /tmp/0.2.0.zip; prima_volta; cd "$RADICE"
  curl -sS $SITO/api/version | grep '"version":"0.2.0"'
  entra admin "$PAROLA"
  local data nuova=scelta-da-luisa
  data=$(chiedi admin /api/admin/users --data '{"name":"luisa"}' | python3 -c 'import json,sys; print(json.load(sys.stdin)["password"])')
  entra luisa "$data"
  curl -sS -o /dev/null -b /tmp/luisa.biscotti -c /tmp/luisa.biscotti --data-urlencode "attuale=$data" --data-urlencode "nuova=$nuova" --data-urlencode "ancora=$nuova" $SITO/parola
  chiedi luisa /api/me | tee /dev/stderr | grep -q '"luisa"'
  chiedi admin /api/admin/maps -T mappa-nuova/rimini-mappa.zip -X POST; echo
  for _ in $(seq 300); do chiedi admin /api/admin/maps > /tmp/mappe.json; grep -q '"at":"preparing"' /tmp/mappe.json || break; sleep 1; done
  cat /tmp/mappe.json; echo; grep -q '"at":"done"' /tmp/mappe.json
  sudo cp /etc/ariminum/config.toml /tmp/prima.toml; sudo cp /var/lib/ariminum/utenti.json /tmp/utenti-prima.json
  sudo grep -c github_repo /etc/ariminum/config.toml || echo "il config della 0.2.0 non ha github_repo"

  apri "$(realpath "$RADICE"/fatto/ariminum-v*.zip)"; aggiorna; cd "$RADICE"
  curl -sS $SITO/api/version
  sudo cmp /tmp/prima.toml /etc/ariminum/config.toml; echo "la configurazione è la stessa"
  # chi era dentro è ancora dentro, e chi esce rientra con la sua password
  chiedi luisa /api/me | grep '"luisa"'; entra luisa "$nuova"; chiedi luisa /api/me | grep '"luisa"'
  chiedi admin /api/admin/maps > /tmp/dopo.json; chiedi luisa /api/downloads > /tmp/scarica.json
  python3 - <<'PY'
import json
mappe = json.load(open("/tmp/dopo.json"))["maps"]
uso = next(m for m in mappe if m["using"])
print(uso)
assert uso["sent"] is not None and uso["fits"] and uso["commit"] == "8dd2dc1", "la mappa caricata non è più in uso"
assert uso["original"] is None, "di una mappa della 0.2.0 l'originale non c'è"
scarica = json.load(open("/tmp/scarica.json"))
print(scarica)
assert scarica["game"]["bytes"] > 1e7 and scarica["map"]["bytes"] is None
PY
  # e una zona di quella mappa si scarica ancora
  local zona; zona=$(chiedi luisa /dati/citta.json --compressed | python3 -c 'import json,sys; print(json.load(sys.stdin)["zones"][0]["file"]["name"])')
  [ "$(chiedi luisa "/dati/$zona" -o /dev/null -w '%{http_code}')" = 200 ]; echo "le zone ci sono"
  sudo journalctl -u ariminum --no-pager | tail -5
  cd /tmp/pacchetto/*/ && sudo ./disinstalla.sh
}
installa() {
  local zip; zip=$(realpath fatto/ariminum-v*.zip)
  apri "$zip"; prima_volta; sudo ls -la /var/lib/ariminum
  # come lo legge SMonitor dopo la prima installazione (packaging/action.sh)
  REPO=$(sudo grep -E '^github_repo[[:space:]]*=' /etc/ariminum/config.toml | tail -1 | cut -d'"' -f2 | grep -E '^[A-Za-z0-9_.-]+/[A-Za-z0-9_.-]+$')
  echo "REPO=$REPO"; [ "$REPO" = fmichael98/Ariminum_3DGame ]
  sudo ./disinstalla.sh
  if [ -e /var/lib/ariminum ] || [ -e /etc/ariminum ]; then echo "disinstalla.sh lascia qualcosa"; return 1; fi
  # poi sopra una 0.1.0 vera, se c'è ancora: password sola, niente pannello
  cd "$RADICE"
  if git fetch -q --depth 1 origin 599d583726fffa384d56a6b8111af7554f024600; then
    di_prima 599d583726fffa384d56a6b8111af7554f024600 0.1.0
    apri /tmp/0.1.0.zip; prima_volta
    grep -q '"version":"0.1.0"' <(curl -sS $SITO/api/version) && echo "c'è la 0.1.0"
    sudo cp /etc/ariminum/config.toml /tmp/prima.toml
    apri "$zip"; aggiorna
    sudo cmp /tmp/prima.toml /etc/ariminum/config.toml; echo "l'aggiornamento dalla 0.1.0 ha conservato la configurazione"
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
  # una finta Rimini larga (il centro ripetuto): 14 milioni di triangoli, oltre 1 GB, 60 mila alberi
  if [ -n "${LARGA:-}" ]; then
    pip install -q numpy; mkdir -p /tmp/intera && unzip -q mappa-nuova/rimini-mappa.zip -d /tmp/intera
    python3 lite/prova/finta_larga.py /tmp/intera/rimini-mappa /tmp/larga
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
  cp "$RADICE/Ariminum-windows.zip" /tmp/guida/
  # le mappe da caricare: come si scarica da GitHub (uno zip nello zip), una rovinata a metà, e uno zip d'altro
  (cd mappa-nuova && zip -q -0 /tmp/guida/da-github.zip rimini-mappa.zip rimini-mappa.zip.sha256)
  python3 - <<'PY'
testo = bytearray(open("mappa-nuova/rimini-mappa.zip", "rb").read())
mezzo = len(testo) // 2
testo[mezzo:mezzo + 4000] = bytes(4000)
open("/tmp/guida/rovinata.zip", "wb").write(testo)
PY
  zip -q -j /tmp/guida/altro.zip README.md
  # un gioco «più nuovo», che legge mappe di un altro formato: basta il foglio
  mkdir -p /tmp/nuovo/Ariminum && printf 'MZ finto' > /tmp/nuovo/Ariminum/Ariminum.exe
  echo '{"versione":"9.9.9","commit":"prova","data":"2099-01-01T00:00","formato_mappa":2}' > /tmp/nuovo/Ariminum/versione.json
  (cd /tmp/nuovo && zip -q -r /tmp/guida/gioco-nuovo.zip Ariminum)
  cd /tmp/guida
  npm init -y > /dev/null && npm install --no-audit --no-fund playwright-core@1 > /dev/null
  npx playwright-core install --with-deps chromium-headless-shell > /dev/null
  # dall'indirizzo di casa, senza HTTPS: come si entra davvero
  export URL; URL="http://$(hostname -I | awk '{print $1}'):8119"; export OUT="$RADICE/esito/schermate"
  node prova.mjs
  node pannello.mjs
}
# I download, mentre si gioca: interi, ripresi a metà, in tanti insieme. Dopo `guida`: la mappa in uso è quella caricata.
scarica() {
  entra admin "$PAROLA"
  [ "$(curl -sS -o /dev/null -w '%{http_code} %{redirect_url}' $SITO/scarica/mappa)" = "303 $SITO/accesso" ]; echo "senza accesso: alla porta"
  # a metà, poi il resto
  chiedi admin /scarica/mappa -o /tmp/a-pezzi.zip -r 0-99999999 -w '%{http_code} %{size_download}\n'
  chiedi admin /scarica/mappa -o /tmp/a-pezzi.zip -C - -w '%{http_code} %{size_download}\n'
  cmp /tmp/a-pezzi.zip mappa-nuova/rimini-mappa.zip; echo "la mappa è il pacchetto originale, anche ripresa a metà"
  chiedi admin /scarica/gioco -o /tmp/gioco.zip -D - | grep -i 'content-disposition\|etag\|accept-ranges'
  # otto insieme, piano: il nono aspetta, e chi gioca non se ne accorge
  for _ in $(seq 8); do chiedi admin /scarica/mappa --limit-rate 3M -o /dev/null & done; sleep 2
  [ "$(chiedi admin /scarica/gioco -o /dev/null -w '%{http_code}')" = 503 ]; echo "il nono: riprova fra poco"
  local zona; zona=$(chiedi admin /dati/citta.json --compressed | python3 -c 'import json,sys; print(json.load(sys.stdin)["zones"][0]["file"]["name"])')
  for _ in 1 2 3; do chiedi admin "/dati/$zona" -o /dev/null -w 'una zona intanto: %{http_code} in %{time_total} s\n'; done
  ps -C ariminum -o rss=,nlwp=,args= | awk '{print "memoria del server con otto download:", int($1 / 1024), "MB,", $2, "fili"}'
  # shellcheck disable=SC2046
  kill $(jobs -p); wait || true
  sudo sh -c 'du -sm /var/lib/ariminum/mappe/* /var/lib/ariminum/mappe/*/originale.zip /var/lib/ariminum/windows /usr/local/share/ariminum/*'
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
step pacchetto lite/pacchetto.sh mappa fatto Ariminum-windows.zip
step da_020 da_020
step installa installa
step misure misure
step guida guida
step scarica scarica
step resta resta
fine 0
