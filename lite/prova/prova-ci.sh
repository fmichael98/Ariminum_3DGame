#!/usr/bin/env bash
# Tutto il pacchetto, come lo farebbe chi pubblica, e la sua prova: un passo dopo l'altro, ognuno col suo registro in
# esito/. In fatto/ ciò che si porta a casa.
set -uo pipefail
mkdir -p esito fatto
step() {
  local n=$1 t0=$SECONDS; shift
  echo "== $n"
  if "$@" > "esito/$n.txt" 2>&1; then echo "ok $((SECONDS - t0)) s" > "esito/$n.ok"; else echo "FALLITO $n"; tail -60 "esito/$n.txt"; exit 1; fi
}
attrezzi() {
  local v; v=$(grep -A1 'name = "wasm-bindgen"' Cargo.lock | grep version | cut -d'"' -f2)
  [ "$(wasm-bindgen --version 2>/dev/null)" = "wasm-bindgen $v" ] || cargo install wasm-bindgen-cli --version "$v" --locked
}
step attrezzi attrezzi
step nucleo lite/wasm.sh
step citta lite/citta.sh mappa fatto/dati
ls -lS fatto/dati > esito/dati-elenco.txt
cp -r lite/pagina/src/nucleo fatto/nucleo
