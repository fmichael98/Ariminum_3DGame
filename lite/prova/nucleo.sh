#!/usr/bin/env bash
# I controlli dei crate senza Bevy, uno dopo l'altro: ognuno ha il suo registro in esito/, e se uno non passa gli
# altri si fanno lo stesso.
export CARGO_TERM_COLOR=never
mkdir -p esito
bad=0
step() { local n=$1; shift; echo "== $n"; if "$@" > "esito/$n.txt" 2>&1; then echo ok > "esito/$n.ok"; else bad=1; echo "FALLITO $n"; tail -40 "esito/$n.txt"; fi; }
SENZA=(--workspace --exclude game-client --exclude game)
step formato cargo fmt --all --check
step clippy cargo clippy "${SENZA[@]}" --all-targets --all-features --keep-going -- -D warnings
step prove cargo test "${SENZA[@]}" --all-features --no-fail-fast
step architettura cargo xtask arch
exit $bad
