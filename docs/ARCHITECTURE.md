# Architettura

Esagono a crate. Le dipendenze puntano verso l'interno; `cargo xtask arch` lo
controlla a ogni CI con la tabella in `xtask/src/main.rs`.

```
              ┌──────────── src/main.rs (radice: sceglie i pezzi) ───────────┐
              │                                                              │
   game-map ──┤  legge il pacchetto            disegna, suona, ascolta  ├── game-client
 (adattatore) │                                                              │  (Bevy)
              └────────►  game-app  ◄────────────────────────────────────────┘
                     partita, porte, scenario
                              │
                              ▼
                         game-domain
                 regole pure e deterministiche
```

| Crate | Che cosa fa | Che cosa NON sa |
|---|---|---|
| `game-domain` | movimento, colpi, armi, poligono, scontro, avversari, auto, strade, materie | file, motore, rete, orologio |
| `game-app` | `Session` (la partita), `settings` (le scelte di chi gioca), le porte `CitySource` (da dove viene la città), `Gallery` (le sue immagini, una alla volta), `Drawer` (dove restano le scelte) e `Larder` (dove resta ciò che si è calcolato), `scenery` (ciò che si disegna, in numeri) | glTF, Bevy |
| `game-map` | legge il pacchetto della mappa e dà `World` + `Scenery` | Bevy |
| `game-client` | finestra, luce, arma in mano, effetti, suoni, scritte | il formato della mappa |
| `game` (radice) | riga di comando, mette insieme `game-map` e `game-client` | tutto il resto |
| `game-lite` | cuoce la città leggera: zone, lontananze, indice; rilegge le zone per i colpi | Bevy, il browser |
| `game-browser` | il nucleo in WebAssembly per la pagina: comandi, passi, che cosa si vede | three.js, la rete |
| `ariminum-core` | chi entra e che cosa può fare, quale mappa vale: regole del server della versione leggera | file, rete, cifrari, il gioco |
| `ariminum` | quel server: rotte, file, preparazione delle mappe in un processo a parte | il gioco |

`game-client` e `game-map` non si conoscono. Per questo un giorno un altro
motore (Unreal, per esempio) può stare al posto di `game-client` senza toccare
le regole: vedi `docs/adr/0001-bevy.md`.

La pagina della versione leggera (`lite/pagina`, TypeScript) sta fuori dalla
tabella: parla solo con `game-browser`. Come si fa e come si prova:
[`LITE.md`](LITE.md); perché così: `docs/adr/0010-ariminum-nel-browser.md`.

## La città, due volte

La stessa città arriva in due forme, e non si mescolano:

- **`World`** (dominio), per le regole. `walkable`: dove si sta e che cosa
  ferma un corpo, da `camminabile.json`. `solid`: i triangoli che fermano un
  colpo, ordinati in alberi di scatole, una per zona. `places`: i luoghi.
- **`Scenery`** (app), per gli occhi: mesh, superfici, immagini, alberi.

Per camminare **non** si leggono i triangoli, tranne in due casi: sull'asfalto
(disegnato 12 cm sotto i dati) e per non attraversare un soffitto saltando.

## Il tempo

60 passi al secondo (`units::TICK_RATE`), sempre. `Session::step(&Input)` fa un
passo e lascia gli `Event` accaduti. Il client:

1. legge tasti e mouse in `Asked` (un clic più breve di un passo non si perde);
2. in `FixedUpdate` chiama `step` (solo `flow.rs` cambia la `Session`);
3. disegna fra gli ultimi due passi (`Seen`), e trasforma gli eventi in suoni,
   segni, scritte.

`Asked` e `Seen` stanno in `game_app::seen`: servono a ogni vista, Bevy o pagina.

Stessa città + stesso seme + stessi `Input` = stessa partita, bit per bit: è
ciò che servirà al server. C'è un test che lo controlla.

## Stati che non si possono scrivere

| Tipo | Che cosa impedisce |
|---|---|
| `Axis` | un comando fuori da −1…1, o non numero |
| `Ray` | una direzione non unitaria |
| `Block`, `Terrain`, `FreePlaces` | triangoli senza vertici, reticoli incompleti |
| `weapon::Doing` | ricaricare e sparare insieme |
| `range::Phase` | un punteggio senza una prova, un conto alla rovescia dopo la fine |
| `target::Pose` | colpire un bersaglio a terra |
| `body::Gait` | correre abbassati |
| `scenery::Cover` | una superficie insieme forata e a velo |
| `fighter::Vitals` | essere a terra con della vita, o in piedi senza |
| `settings::Dial` | un'impostazione fuori scala |

## Chi gioca e chi no

Un `Fighter` è un corpo, le sue armi e la sua vita. Chi gioca e gli avversari
sono la **stessa cosa**: un avversario (`mind::Mind`) non sposta il corpo e non
decide se colpisce, **preme i tasti** (`Moves`, `Hands`) dello stesso corpo.
Sbaglia perché la mano gli trema, si stanca di stare fermo, sente gli spari.
I percorsi (`nav::Footpaths`) si camminano una volta per arena, con le stesse
regole di un corpo. Senza confini se ne camminano 150 metri intorno a chi
gioca, e altri man mano che va avanti, un riquadro alla volta: a pezzi o tutta
insieme, la rete è la stessa.

Ordine di un passo di `Skirmish`: le menti decidono, tutti si muovono, poi i
colpi, tutti insieme; poi chi torna, poi l'orologio.

## L'auto

`car::Car` è un corpo vero, libero di girarsi in ogni modo (`around::Mass`), su
quattro molle che seguono il suolo (`car/springs`) e spinto da gomme, motore e
freni (`car/tyres`). Che cosa tocca la carrozzeria lo risolve Rapier, che della
città riceve solo i quadrati di 8 metri intorno all'auto (`around::Around`) e
sta in un file solo, `around/solids.rs` ([ADR 0007](adr/0007-il-corpo-dell-auto.md)).
Con quali numeri, e perché: [`GUIDA.md`](GUIDA.md). `drive::Drive` ci mette intorno
la città: da quale strada si parte (`streets`), chi finisce nel fiume, chi
chiede di tornare in strada. Tastiera e controller diventano gli stessi
`Pedals`; la guida automatica pure, e serve per le prove.

## Le schermate del client

`Screen`: `Loading` → `Menu` ⇄ `Playing`. `Loading` dura finché non si sa che
mappa è: la città si prepara dietro il menu, e anche mentre si gioca
([ADR 0008](adr/0008-si-gioca-mentre-la-citta-arriva.md)). Chi ha bisogno di
`Town` può non trovarla ancora. `loading.rs` ha i fili che lavorano, `city.rs`
veste i pezzi e li consegna, `start.rs` fa entrare quando intorno c'è tutto.
Ciò che è di una partita ha `DespawnOnExit(Screen::Playing)`. Le scelte stanno in
`Choices`: chi ne dipende (ora, grafica, volume) se ne accorge da solo, anche a
partita in corso.

## Aggiungere una modalità

Una modalità è un modulo del dominio come `range` o `skirmish`: ha il suo
stato, un `step`, i suoi eventi in `event::Event`. Si aggiunge a
`session::Mode` e a `settings::Play`, e il menu la mostra.
