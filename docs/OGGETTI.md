# Gli oggetti della strada

Che cosa fa ognuno quando lo si urta, lo si spinge o gli si spara, e dove si cambia. Il perché: [ADR
0009](adr/0009-gli-oggetti-della-strada.md).

**I numeri stanno in un posto solo**, `crates/domain/src/things/manners.rs`. Una riga per tipo:

```rust
//                    cede a (km/h), toglie, peso ×, attrito, ferma i colpi, colpi per romperlo
Self::Lamp => of(At(30.0), 0.3, 1.0, 0.5, true, 1),
```

Cambiato un numero, `cargo test --release -p game-domain loose -- --nocapture` dice che cosa succede adesso.

## La tabella

«Resta» è la velocità dell'auto subito dopo averlo preso in pieno, in parti di quella che aveva.

| Che cosa | Cede a | Resta (a km/h) | A piedi | Proiettili |
|---|---|---|---|---|
| Sedia, tavolino, lavagnetta, cono | subito, vola | 0,98 (40) | si sposta camminandoci contro | passano; il colpo lo sposta |
| Bicicletta, transenna | subito | 0,95 (40) | si spinge | passano |
| Cestino | 9 | 0,94 (40) | fermo | li ferma |
| Vaso | subito; oltre 15 va in pezzi | 0,90 (40) | quasi fermo | li ferma; tre colpi, uno se è piccolo |
| Fioriera | subito | 0,75 (40) | ferma | li ferma |
| Cassonetto | subito, rotola | 0,81 (40) | si spinge piano | li ferma |
| Scooter | subito | 0,82 (40) | si spinge piano | li ferma |
| Panchina | 14 | 0,83 (40) | ferma; ci si sale | passano |
| Cartello | 15 | 0,95 (40) | fermo | il palo li ferma |
| Ombrellone | 15 | 0,93 (40) | sotto si passa, sopra si cammina | passano il telo |
| Catena | 20, o con il suo paletto | — | ferma | passano |
| Rastrelliera, totem | 21 (totem alti 25) | — | fermi | passano, li ferma |
| Paletto di ferro | 22 | — | fermo | li ferma |
| Parcometro, cassetta della posta | 23 | — | fermi | li fermano |
| Lampione | 30 | 0,73 (50) | fermo | un colpo alla lampada la spegne |
| Lampione di ghisa (oltre 200 kg) e palo alto (oltre 7,4 m) | 45 | 0,61 (70) | fermo | come sopra |
| Paracarro, sfera, panchina di pietra | mai | si ferma | fermi | li fermano |
| Siepe, cespuglio | ci si passa | rallenta | rallenta a poco più di metà | passano |
| Parapetto di vetro | 7, va in pezzi | — | fermo | due colpi |
| Pavimento di vetro | mai | — | regge | resta il segno |
| Un tipo nuovo | subito se è appoggiato, 25 se è fissato, mai se ha radici | | | |

- **Poco sotto la soglia** (dal 65%) si piega e resta storto: l'auto ci sbatte come contro un muro.
- **Di striscio** conta solo la velocità contro l'oggetto: un lampione strusciato a 45 km/h resta in piedi.
- **Attraverso un altro oggetto** l'urto passa: se l'auto spinge una rastrelliera contro un cestino, cede anche il
  cestino. Contro una pietra invece ci si ferma.
- Se la mappa dice che una sedia è fissata, cede a 15; se dice che un cestino è solo appoggiato, parte subito.

## L'ombrellone

Il telo sono le falde vere del modello, inclinate: ci si cammina sopra in salita e in discesa, e chi salta da sotto ci
batte la testa. Abbattuto, il piede resta avvitato e palo e telo vanno ognuno per conto suo; chi ci era sopra cade.

Quelli che la mappa ha visto **chiusi** nel gioco si aprono, tranne due su dieci: quali, lo dice il loro nome, e sono
sempre gli stessi (`stays_closed`). Il modello aperto è quello della mappa alto quasi uguale, col colore del telo
chiuso; se la mappa non ne ha nessuno, ne facciamo uno noi (`crates/map/src/things.rs`). Resta chiuso anche quello che
aperto entrerebbe in un muro. Quelli che la mappa ha visto aperti restano aperti.

## Quando tornano a posto

Dodici secondi dopo che si sono fermati, se non li si vede: dietro le case da 38 metri in su, o in piena vista solo da
molto lontano (130 metri, e 75 volte la loro altezza: un lampione di quattro metri e mezzo da 340). Mai a meno di quattro
metri da qualcuno. Una partita nuova ricomincia con la città intera.

## Provare senza la città vera

`fixtures::furnished` mette in un cortile o su un piano gli oggetti che si vogliono; `fixtures::bar` un dehors intero.

```sh
cargo test --release -p game-domain loose -- --nocapture       # soglie, spinte, cadute: dieci secondi
cargo test --release -p game-domain -- --ignored --nocapture half_an_hour   # mezz'ora fra duecento oggetti
cargo test --release -p game-app -- --ignored --nocapture wreck             # quanto costa un passo
```
