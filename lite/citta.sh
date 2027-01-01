#!/usr/bin/env bash
# Cuoce la città leggera: dal pacchetto della mappa (docs/MAPPA.md, variante --leggera) ai file che scarica il browser.
# Uso: lite/citta.sh CARTELLA-DEL-PACCHETTO CARTELLA-DI-USCITA
# Ogni file che si comprime diventa .gz e l'originale se ne va: il server dà quello.
set -euo pipefail
PACCHETTO=$(realpath "$1"); mkdir -p "$2"; USCITA=$(realpath "$2")
cd "$(dirname "$0")/.."
cargo build --locked --release -p game-lite
TARGET=$(cargo metadata --no-deps --format-version 1 | python3 -c 'import json,sys; print(json.load(sys.stdin)["target_directory"])')
"$TARGET/release/cuoci" "$PACCHETTO" "$USCITA"
find "$USCITA" -type f \( -name '*.bin' -o -name '*.json' \) -print0 | xargs -0 -P "$(nproc)" -n 8 gzip -9 -n -f
echo "città: $(du -sm "$USCITA" | cut -f1) MB compressa"
