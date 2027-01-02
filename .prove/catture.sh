#!/usr/bin/env bash
G=target/release/game; C="$PWD/mappe/centro"
momenti() { python3 -c "print(','.join(f'{$1+i*$2:.2f}' for i in range($3)))"; }
scatta() { # nome, momenti, resto
  timeout 1200 xvfb-run -a $G --map "$C" --now --mode guida --hour giorno --quality low --size 960x540 --capture-fps 20 --capture "uscita/$1" --capture-at "$2" "${@:3}" > "uscita/$1.txt" 2>&1
  grep -E "ERROR|panick" "uscita/$1.txt" | head -5 > "uscita/$1-log.txt"; rm "uscita/$1.txt"
}
P="Piazza Tre Martiri"
scatta sgommata $(momenti 0.1 0.1 60) --script burn --place "$P"
scatta derapata $(momenti 0.5 0.1 45) --script slide --start=-420,-330,45,0
scatta curva $(momenti 1.0 0.1 34) --script bend --place "Arco d'Augusto"
scatta retro $(momenti 0.5 0.1 70) --script back --place "Arco d'Augusto"
