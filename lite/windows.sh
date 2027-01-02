#!/usr/bin/env bash
# Lo zip del gioco per Windows come lo scarica chi entra: la cartella del flusso «Windows», con dentro un foglio che
# dice che cos'è (versione.json: lo legge `cuoci --gioco`).
# Uso: lite/windows.sh CARTELLA-CON-Ariminum COMMIT QUANDO ZIP      (QUANDO: 2027-01-02T01:21, quello del giro)
set -euo pipefail
DA=$(realpath "$1"); COMMIT=$2; DATA=${3:0:16}; ZIP=$(realpath -m "$4")
cd "$(dirname "$0")/.."
[ -f "$DA/Ariminum/Ariminum.exe" ] || { echo "in $DA non c'è Ariminum/Ariminum.exe"; exit 1; }
git cat-file -e "$COMMIT^{commit}" 2>/dev/null || git fetch -q --depth 1 origin "$COMMIT"
# versione e formato della mappa si leggono dal sorgente di quel commit
VERSIONE=$(git show "$COMMIT:Cargo.toml" | sed -n '/^\[workspace.package\]/,/^\[/s/^version *= *"\(.*\)"/\1/p')
FORMATO=$(git show "$COMMIT:crates/map/src/package.rs" | sed -n 's/^pub const FORMAT: u32 = \([0-9]*\);/\1/p')
[ -n "$VERSIONE" ] && [ -n "$FORMATO" ]
printf '{"versione":"%s","commit":"%s","data":"%s","formato_mappa":%s}\n' "$VERSIONE" "${COMMIT:0:7}" "$DATA" "$FORMATO" | tee "$DA/Ariminum/versione.json"
rm -f "$ZIP"
(cd "$DA" && zip -q -r -X -9 "$ZIP" Ariminum)
echo "$ZIP: $(stat -c %s "$ZIP") byte"
