#!/usr/bin/env bash
# Il nucleo del gioco per il browser: crates/browser in WebAssembly, con la sua porta per JavaScript,
# in lite/pagina/src/nucleo (non va nella repo: si rifà).
# Serve: la toolchain della repo con wasm32-unknown-unknown, e wasm-bindgen della versione scritta in Cargo.lock.
set -euo pipefail
cd "$(dirname "$0")/.."
TARGET=$(cargo metadata --no-deps --format-version 1 | python3 -c 'import json,sys; print(json.load(sys.stdin)["target_directory"])')
cargo build --locked --profile wasm --target wasm32-unknown-unknown -p game-browser
rm -rf lite/pagina/src/nucleo
wasm-bindgen --target web --remove-name-section --remove-producers-section --out-dir lite/pagina/src/nucleo "$TARGET/wasm32-unknown-unknown/wasm/game_browser.wasm"
echo "nucleo: $(stat -c %s lite/pagina/src/nucleo/game_browser_bg.wasm) byte, $(gzip -9 -c lite/pagina/src/nucleo/game_browser_bg.wasm | wc -c) compresso"
