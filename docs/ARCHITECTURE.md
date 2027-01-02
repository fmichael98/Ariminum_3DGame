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
| `game-app` | `Session` (la partita), `settings` (le scelte di chi gioca), le porte `CitySource` (da dove viene la città), `Gallery` (le sue immagini, una alla volta), `Drawer` (dove restano le scelte), `Folder` (i file che chi gioca trova e manda) e `Larder` (dove resta ciò che si è calcolato), `scenery` (ciò che si disegna, in numeri) | glTF, Bevy |
| `game-map` | legge il pacchetto della mappa e dà `World` + `Scenery` | Bevy |
| `game-client` | finestra, luce, arma in mano, effetti, suoni, scritte | il formato della mappa |
| `game` (radice) | riga di comando, mette insieme `game-map` e `game-client` | tutto il resto |

`game-client` e `game-map` non si conoscono. Per questo un giorno un altro
motore (Unreal, per esempio) può stare al posto di `game-client` senza toccare
le regole: vedi `docs/adr/0001-bevy.md`.

## La città, due volte

La stessa città arriva in due forme, e non si mescolano:

- **`World`** (dominio), per le regole. `walkable`: dove si sta e che cosa
  ferma un corpo, da `camminabile.json`. `solid`: i triangoli che fermano un
  colpo, ordinati in alberi di scatole, una per zona. `places`: i luoghi.
- **`Scenery`** (app), per gli occhi: mesh, superfici, immagini, alberi, oggetti.

Per camminare **non** si leggono i triangoli, tranne in due casi: sull'asfalto
(disegnato 12 cm sotto i dati) e per non attraversare un soffitto saltando.

### Le superfici

`Scenery::surfaces` dice come sono e, in `weave`, come non farle ripetere: la regola e
le misure sono della mappa (`crates/map/data/ripetizioni.json`). `app::whole` riconta
le ripetizioni, `client/src/weave.rs` e `assets/shaders/trama.wesl` le staccano punto
per punto ([ADR 0011](adr/0011-le-superfici-non-si-ripetono.md)).

### Ciò che si muove

Panchine, lampioni, sedie non sono nella città: sono `World::things`. La città è
in comune fra tutte le copie di un `World`; gli oggetti ogni partita li ha per
sé, e ricorda solo quelli che non sono al loro posto. Quindi **dove si passa si
chiede a `World`** (`push_out`, `first_hit`, `footing`), non a `walkable()` o
`solid()`, che non sanno se una panchina c'è ancora. `things/manners.rs` è la
sola tabella di chi vola, chi si piega e chi non si muove; a muoverli è `Around`
([ADR 0009](adr/0009-gli-oggetti-della-strada.md), [`OGGETTI.md`](OGGETTI.md)).

## Il tempo

60 passi al secondo (`units::TICK_RATE`), sempre. `Session::step(&Input)` fa un
passo e lascia gli `Event` accaduti. Il client:

1. legge tasti e mouse in `Asked` (un clic più breve di un passo non si perde);
2. in `FixedUpdate` chiama `step` (solo `flow.rs` cambia la `Session`);
3. disegna fra gli ultimi due passi (`Seen`), e trasforma gli eventi in suoni,
   segni, scritte.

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
| `settings::Foes` | avversari senza un livello, o un livello per i bersagli |
| `session::Whence` | una partita che comincia in un posto senza dire quale |
| `atlas::Berth` | un luogo proprio senza nome, o fuori dai numeri |
| `view::View` | una mappa più vicina, più lontana o più in là della città |
| `car::tuning::Tuning` | una manopola della guida mancante o fuori scala |
| `things::manners::Gives` | un oggetto che si stacca senza una velocità a cui lo fa |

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
colpi, tutti insieme; poi chi torna, poi l'orologio. Dopo il passo, `settle`:
chi ha spinto o colpito un oggetto lo muove, e il mondo cambia lì.

## L'auto

`car::Car` è un corpo vero, libero di girarsi in ogni modo (`around::Mass`), su
quattro molle che seguono il suolo (`car/springs`) e spinto da gomme, motore e
freni (`car/tyres`). Che cosa tocca la carrozzeria lo risolve Rapier, che della
città riceve solo i quadrati di 8 metri intorno all'auto (`around::Around`) e
sta in un file solo, `around/solids.rs` ([ADR 0007](adr/0007-il-corpo-dell-auto.md)).
Con quali numeri, e perché: [`GUIDA.md`](GUIDA.md). `drive::Drive` ci mette intorno
la città: da quale strada si parte (`streets`), chi finisce nel fiume, chi
chiede di tornare in strada. Tastiera e controller diventano gli stessi
`Pedals`; la guida automatica pure, e serve per le prove. Come si sente è un
`car::tuning::Tuning`: fa parte della partita, e il pannello lo cambia in corsa.

`reel::Reel` scrive gli ultimi secondi di chi guida, `reel::Tape` li riguida
identici; `trial` sono i guidatori con mani umane e ciò che si misura di loro.

## Le schermate del client

`Screen`: `Loading` → `Menu` ⇄ `Playing`. `Loading` dura finché non si sa che
mappa è: la città si prepara dietro il menu, e anche mentre si gioca
([ADR 0008](adr/0008-si-gioca-mentre-la-citta-arriva.md)). Chi ha bisogno di
`Town` può non trovarla ancora. `loading.rs` ha i fili che lavorano, `city.rs`
veste i pezzi e li consegna, `start.rs` fa entrare quando intorno c'è tutto.
Ciò che è di una partita ha `DespawnOnExit(Screen::Playing)`. Le scelte stanno in
`Choices`: chi ne dipende (ora, grafica, volume) se ne accorge da solo, anche a
partita in corso.

### Le pagine

`menu::Page` è la pagina aperta; finché ce n'è una e si gioca, il gioco aspetta
(`flow::Paused`). Che cosa c'è in una pagina lo dice `menu/rows.rs`, senza
disegno e senza mani, e si prova così; `menu/sheet.rs` la disegna, `menu.rs`
traduce mouse, tasti e controller nelle stesse domande. Una riga nuova è una
voce di `Row` con la sua forma: fa, si sceglie, si gira, si trascina. In alto a
sinistra di ogni pagina, a 120 dal bordo e fino a 72 dall'alto, non si mette
niente: è il posto della riga che dice quali versioni di mappa e gioco si
guardano.

La mappa intera (`worldmap.rs`) chiede a `app::view` quanta città si vede e ad
`app::signs` quali nomi ci stanno; `marks.rs` tiene ciò che chi gioca ha segnato
(`app::atlas`), lo scrive appena cambia e mostra la destinazione nel mondo.

La risoluzione non tocca il monitor: a schermo intero cambia la tela su cui si
dipinge la città (`canvas.rs`), le scritte restano quelle dello schermo.

## Aggiungere una modalità

Una modalità è un modulo del dominio come `range` o `skirmish`: ha il suo
stato, un `step`, i suoi eventi in `event::Event`. Si aggiunge a
`session::Mode` e a `settings::Play`, e il menu la mostra. Chi gioca ne vede tre
(`Play`): guida, sparatutto, esplora; i bersagli sono il più facile degli
avversari, non una modalità.
