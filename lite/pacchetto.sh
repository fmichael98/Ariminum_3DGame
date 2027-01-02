#!/usr/bin/env bash
# Lo zip di Ariminum lite da caricare in SMonitor: il server, il programma che prepara le mappe, la pagina, la città
# cotta, gli script d'installazione.
# Uso (dalla radice della repo, su Linux x86_64):
#   lite/pacchetto.sh CARTELLA-DEL-PACCHETTO-LEGGERO [cartella-di-uscita] [ZIP-DEL-GIOCO-PER-WINDOWS]
# Lo zip per Windows è quello del flusso «Windows» (artefatto Ariminum-windows): chi entra lo scarica dal menu.
# Serve: la toolchain con wasm32-unknown-unknown, wasm-bindgen, Node 22, zip. La città già cotta in
# CARTELLA-DI-USCITA/dati si tiene com'è.
set -euo pipefail
MAPPA=$(realpath "$1"); mkdir -p "${2:-dist}"; USCITA=$(realpath "${2:-dist}")
WINDOWS=${3:+$(realpath "$3")}
cd "$(dirname "$0")/.."
V=$(cargo metadata --no-deps --format-version 1 | python3 -c 'import json,sys; print(next(p["version"] for p in json.load(sys.stdin)["packages"] if p["name"] == "ariminum"))')
TARGET=$(cargo metadata --no-deps --format-version 1 | python3 -c 'import json,sys; print(json.load(sys.stdin)["target_directory"])')
NOME=ariminum-v$V

echo "== nucleo e pagina"
lite/wasm.sh
(cd lite/pagina && { [ -d node_modules ] || npm ci --no-audit --no-fund; } && npm run build)
echo "== città"
[ -f "$USCITA/dati/citta.json.gz" ] || lite/citta.sh "$MAPPA" "$USCITA/dati"
echo "== server"
cargo build --locked --profile dist -p ariminum -p game-lite
[ "$("$TARGET/dist/ariminum" --version)" = "ariminum $V" ] || { echo "il programma non è la versione $V"; exit 1; }

echo "== zip"
LAVORO=$(mktemp -d); trap 'rm -rf "$LAVORO"' EXIT
mkdir -p "$LAVORO/$NOME"
cp lite/impacco/* LICENSE "$LAVORO/$NOME/"
cp "$TARGET/dist/ariminum" "$TARGET/dist/cuoci" "$LAVORO/$NOME/"
cp -r lite/pagina/dist "$LAVORO/$NOME/web"
cp -r "$USCITA/dati" "$LAVORO/$NOME/web/dati"
if [ -n "$WINDOWS" ]; then
  mkdir "$LAVORO/$NOME/windows"
  cp "$WINDOWS" "$LAVORO/$NOME/windows/gioco.zip"
  "$TARGET/dist/cuoci" --gioco "$WINDOWS" | python3 -c 'import json,sys; print(json.dumps({"file": "gioco.zip", **json.load(sys.stdin)}, indent=2))' > "$LAVORO/$NOME/windows/gioco.json"
  cat "$LAVORO/$NOME/windows/gioco.json"
fi
# ciò che si comprime, una volta per tutte: il server dà il .gz
find "$LAVORO/$NOME/web" -type f \( -name '*.js' -o -name '*.css' -o -name '*.wasm' -o -name '*.svg' -o -name '*.html' -o -name '*.glb' \) -print0 | xargs -0 gzip -9 -n
chmod 755 "$LAVORO/$NOME/"*.sh "$LAVORO/$NOME/ariminum" "$LAVORO/$NOME/cuoci"
rm -f "$USCITA/$NOME.zip"
(cd "$LAVORO" && zip -q -r -X -n .gz:.jpg:.png:.woff2:.zip "$USCITA/$NOME.zip" "$NOME")
PESO=$(stat -c %s "$USCITA/$NOME.zip")
echo "fatto: $USCITA/$NOME.zip ($PESO byte)"
# SMonitor si ferma a 200 MB: qui un po' prima
[ "$PESO" -le 180000000 ] || { echo "è troppo pesante per SMonitor: senza il gioco per Windows, che si carica dal pannello"; exit 1; }
