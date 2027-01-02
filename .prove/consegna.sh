#!/usr/bin/env bash
# consegna.sh CARTELLA RAMO: mette testi e immagini in un ramo a parte, da guardare.
set -euo pipefail
cd "$1"
find . -name '*.png' | while read -r f; do command -v convert > /dev/null && convert "$f" -quality 88 "${f%.png}.jpg" && rm "$f"; done
find . -type f -size +3M -delete
git init -q . && git config user.name "github-actions[bot]" && git config user.email "41898282+github-actions[bot]@users.noreply.github.com"
git add -A && git commit -qm "Prove di ${GITHUB_SHA::7} [skip ci]"
git push -q --force "https://x-access-token:${GH_TOKEN}@github.com/${GITHUB_REPOSITORY}" "HEAD:$2"
