#!/usr/bin/env bash
# consegna.sh CARTELLA RAMO: mette registri e schermate in un ramo a parte (uno solo, si riscrive), da guardare.
set -euo pipefail
cd "$1"
git init -q . && git config user.name "github-actions[bot]" && git config user.email "41898282+github-actions[bot]@users.noreply.github.com"
git add -A && git commit -qm "Prove di ${GITHUB_SHA::7} [skip ci]"
git push -q --force "https://x-access-token:${GH_TOKEN}@github.com/${GITHUB_REPOSITORY}" "HEAD:$2"
