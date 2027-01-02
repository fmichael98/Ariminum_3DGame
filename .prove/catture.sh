#!/usr/bin/env bash
# catture.sh PEZZO DI QUANTI: le righe del giro che toccano a questa macchina
set +e; shopt -s extglob; mkdir -p uscita casa/Ariminum/luoghi; cp .prove/miei-luoghi.txt casa/Ariminum/luoghi/
n=0; while read -r r; do [ -z "$r" ] && continue; n=$((n+1)); [ $((n % $2)) = $1 ] || continue
N=${r%% *}; v=${r#* }; a=${v#*-- }; v=${v%%-- *}; A=0.6 ORA=giorno Q=low S=1280x720 M=centro; eval "$v"
T=$(date +%s); eval "HOME=$PWD/casa timeout 1500 xvfb-run -a -s '-screen 0 ${SCHERMO:-${S}}x24' ./game --map $PWD/mappe/$M --assets $PWD/assets --hour $ORA --quality $Q --size $S --capture-fps 10 --capture $PWD/foto/$N --capture-at $A $a" > log.txt 2>&1 < /dev/null
echo "$N esce $? in $(( $(date +%s)-T )) s" >> uscita/diario-$1.txt; grep -E "ERROR|panick" log.txt | grep -viE "alsa|audio|sound" | cut -c1-300 | head -4 >> uscita/diario-$1.txt; unset SCHERMO
i=0; for f in foto/$N/*.png; do i=$((i+1)); s=; [ $(ls foto/$N/*.png | wc -l) -gt 1 ] && s=-$i; cp $f uscita/$N$s.png; done; done < .prove/giro.txt
