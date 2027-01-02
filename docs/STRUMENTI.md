# Strumenti

## Controlli

```sh
cargo xtask check --core   # formato, lint, test, architettura: senza Bevy, un minuto
cargo xtask check          # tutto, come la CI
cargo xtask arch           # solo chi dipende da chi
```

## Guardare il gioco senza una persona

```sh
cargo run --release -- --map /…/rimini-mappa --now --capture captures \
    --capture-at 1,1.4 --script aim --size 1600x900 --quality high
```

Il gioco disegna `--capture-fps` fotogrammi per ogni secondo **di gioco**, per
quanto sia lenta la macchina, salva le schermate nei momenti chiesti ed esce.
`--script`: `look` (fermo), `fire` (spara dal fianco), `aim` (mira e spara),
`burst` (dodici colpi, poi fermo: si guardano i segni), `pistol`, `reload`,
`run` (comincia la prova), `bot` (gioca da solo una partita), `watch` (gira
intorno al primo avversario: per guardare figure e animazioni), `drive` (con
`--mode guida`: l'auto segue le strade da sola). Sempre in auto: `burn`
(sgommata), `crash` (a tutto gas), `bend` (in curva), `behind` (guarda dietro),
`over` (ribaltata in partenza), `tune` (con il pannello di F4 aperto, e poi salva come F8). A piedi, con `--mode poligono`: `walk` (sempre
avanti, contro ciò che c'è) e `climb` (un balzo lungo in avanti, per salire su
un ombrellone) e, a piedi, `fly` (in volo). `--mode`,
`--place`, `--hour` e `--level` scelgono la partita; senza `--now` si vede il
menu. `--start EST,NORD,DIREZIONE,SU` sceglie il punto, a piedi e in auto; con un quinto
numero, `…,ALTO`, gli occhi stanno fermi a tanti metri da terra, senza arma e senza
scritte: per guardare dall'alto, o due versioni dallo stesso punto.

`--page prima|audio|video|comandi|luoghi|nome|mappa|mappa-intera|crediti` apre una
pagina: del menu, o con `--now` della pausa. I luoghi propri e la destinazione si
prendono da `$HOME/Ariminum/luoghi/miei-luoghi.txt`. Lo schermo finto va fatto grande
quanto la finestra: `xvfb-run -a -s "-screen 0 2560x1440x24"`.

`--capture-all SECONDI` salva ogni fotogramma, per farne un filmato, e
`--replay FILE` riguida una registrazione fatta con F8. Le registrazioni si fanno
anche senza nessuno, su strade vere:
`cargo run --release -p game-map --example guida -- nastro PACCHETTO EST,NORD,GRADI,METRI gta 60 tasti FILE`.
Misure e grafici della guida: [`GUIDA.md`](GUIDA.md).

**Senza scheda video** (le sessioni cloud) serve un Vulkan software e uno
schermo finto:

```sh
apt-get install -y mesa-vulkan-drivers libasound2-dev libudev-dev libwayland-dev libxkbcommon-dev
xvfb-run -a cargo run --release -- …
```

Ogni fotogramma dura da mezzo secondo a due: `--capture-fps 6` basta quasi
sempre. I tempi non dicono niente sulle prestazioni: quelle si misurano
su un PC vero, con F3. Le schermate si guardano **prima** di dire che una cosa
grafica funziona.

## Misurare se una superficie si ripete

```sh
cargo test --release -p game --test ripetizione -- --nocapture                       # immagini inventate
ARIMINUM_MAPPA=/…/rimini-mappa ARIMINUM_CAMPIONI=/tmp cargo test --release …          # quelle vere
```

Dipinge sei superfici viste dall'alto, prima e dopo, e dice quanto ognuna somiglia a
sé stessa una ripetizione più in là (1 = identica). Con `ARIMINUM_CAMPIONI` lascia lì
`prima.pgm` e `dopo.pgm`. Serve una scheda video, anche finta: dove non c'è non misura
niente, a meno che `ARIMINUM_SCHEDA` dica che deve esserci (nella CI lo dice).

## Rifare le armi

`assets/armi/*.glb` le costruisce `scripts/armi.py` con Blender usato come
libreria di Python: forme, usura agli spigoli e mani inguantate sono numeri
scritti lì. Il disegno è nostro; non si parte da modelli veri.

```sh
pip install bpy scikit-image pillow
scripts/armi.py assets/armi --guarda /tmp/armi --crudo   # solo immagini, 2-3 minuti
scripts/armi.py assets/armi                              # cuoce i fogli: un quarto d'ora per arma
```

Le misure (mirino, bocca, impugnatura) devono restare quelle di
`models::measure`, o si mira storto.

## Rifare i suoni delle mani sulle armi

`scripts/suoni_armi.py assets/suoni` li monta dai colpi di Kenney (CC0) che
sono già lì: attacchi corti, senza il ferro che risuona, in fila come i gesti.

## Rifare l'auto

`assets/suoni/motore/` lo costruisce `scripts/suoni_motore.py`, da suoni liberi di
tre repo (nel file c'è quali); con `--prova CARTELLA` scrive un'accelerazione
per voce, da ascoltare senza il gioco.

`assets/veicoli/rav4.glb` lo prepara `scripts/auto.py`, sempre con Blender, da
un modello libero (CC BY 4.0, autore nella pagina Crediti): toglie i fregi,
mette una targa inventata, separa le ruote, dà nome a fari e stop, rende
trasparenti i vetri. L'originale non è nella repo. I nomi `RUOTA_1..4`, `FARI`
e `STOP` li cerca `client/src/car.rs`.

Poi `scripts/auto_misure.py` (basta `numpy`) la porta alle misure vere: le stesse di
`domain/src/car.rs`, o una prova lo dice.
