#!/usr/bin/env bash
# mani.sh: il gioco vero, in tempo reale, con mouse e tastiera finti
set +e; mkdir -p uscita casa2/.config/openbox; export HOME=$PWD/casa2 DISPLAY=:77; unset XDG_CONFIG_HOME
echo '<openbox_config xmlns="http://openbox.org/3.4/rc"><applications><application class="*"><decor>no</decor><position force="yes"><x>0</x><y>0</y></position></application></applications></openbox_config>' > casa2/.config/openbox/rc.xml
Xvfb :77 -screen 0 1920x1080x24 > /dev/null 2>&1 & sleep 2; openbox --config-file $HOME/.config/openbox/rc.xml > /dev/null 2>&1 & sleep 1
./game --map $PWD/mappe/centro --assets $PWD/assets --quality low --windowed --size 960x540 --hour giorno --mode esplora --place "Piazza Cavour" > uscita/mani-log.txt 2>&1 &
G=$!; n=0; R=960x540+0+0
foto(){ sleep ${2:-2}; n=$((n+1)); import -window root -crop $R +repage uscita/mani-$(printf %02d $n)-$1.png; }
punta(){ xdotool mousemove $1 $2; sleep 0.8; }; clic(){ punta $1 $2; xdotool mousedown 1; sleep 0.5; xdotool mouseup 1; sleep 0.8; }
tasto(){ for k in "$@"; do xdotool keydown $k; sleep 0.25; xdotool keyup $k; sleep 0.6; done; }
gioca(){ for i in $(seq 1 30); do sleep 1; [ $(grep -c "one plays" uscita/mani-log.txt) -gt $1 ] && break; done; }
for i in $(seq 1 60); do sleep 3; grep -q "the city is whole" uscita/mani-log.txt && break; done; sleep 5
xdotool windowfocus $(xdotool search --name ARIMINUM | tail -1); sleep 1
foto menu; tasto Down Right; foto freccia-da-esplora-a-guida
clic 328 202; foto clic-su-sparatutto
clic 406 202; foto clic-su-esplora
clic 115 268; foto si-sceglie-sulla-mappa 3
punta 600 250; for i in 1 2 3; do xdotool click 4; sleep 0.4; done; foto mappa-ingrandita
xdotool mousedown 1; for i in $(seq 1 10); do xdotool mousemove_relative -- -25 12; sleep 0.25; done; xdotool mouseup 1; foto mappa-trascinata
tasto Escape; foto di-nuovo-menu
clic 150 165; gioca 0; foto si-esplora 3
tasto v; for i in 1 2 3 4 5; do xdotool click 4; sleep 0.4; done; xdotool keydown w space; foto volo-piu-veloce 1; tasto v; foto uscita-dal-volo-in-aria 0; xdotool keyup w space
foto a-terra 6
tasto m; foto mappa-in-gioco 3
clic 640 170; foto destinazione-messa
tasto m; foto segno-nel-mondo
tasto Escape; foto pausa
clic 130 200; foto nome-proposto
xdotool type --delay 250 "Casa mia"; foto nome-scritto
tasto Return; foto salvato
clic 130 225; foto i-miei-luoghi
tasto Right Return; sleep 1; xdotool type --delay 250 "Mare"; tasto Return; foto rinominato
tasto Escape; clic 130 275; foto impostazioni-in-gioco
punta 360 147; xdotool mousedown 1; sleep 0.5; xdotool mousemove 300 147; sleep 0.8; xdotool mouseup 1; foto volume-trascinato
tasto Down; xdotool keydown Left; sleep 2; xdotool keyup Left; foto motore-abbassato-tenendo-premuto
tasto Tab Down Right; sleep 3; R=1280x720+0+0; foto finestra-a-1280x720 3
tasto Left; sleep 2; tasto Escape Escape; R=1920x1080+0+0; foto si-riprende 3
tasto Escape Down Down Down Return; foto luoghi-di-nuovo; c=$(grep -c "one plays" uscita/mani-log.txt); tasto Return; gioca $c; foto riparte-dal-mio-luogo 3
tasto Escape Down Down Down Return Right Right Return; foto sicuro; tasto Return; foto tolto
cp casa2/Ariminum/luoghi/miei-luoghi.txt uscita/mani-luoghi.txt; cp casa2/.config/Ariminum/impostazioni.txt uscita/mani-impostazioni.txt
kill -0 $G && echo "ancora vivo" >> uscita/mani-log.txt; kill $G
