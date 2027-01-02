# Quanto costa un fotogramma

Si misura in due modi:

- **sul PC vero**, con F3: fotogrammi, il più lento degli ultimi tre secondi,
  scheda video, processore, pixel disegnati, i cinque passaggi più cari;
- **nelle catture** (`docs/STRUMENTI.md`): alla fine il gioco scrive nel log
  `cost on the card … ms nome`. Con il rendering software contano solo i
  rapporti fra i passaggi.

## Sul PC dell'autore

| Data | Versione | Dove | Fotogrammi | Note |
|---|---|---|---|---|
| 31/12/2026 | prima dell'ADR 0006 | in auto, est 83 nord 534 | 79 (12,6 ms) | «lagga abbastanza»; grafica e risoluzione non dette |

Dopo l'ADR 0006: **da misurare**.

## Che cosa si sa

- La città intera sono 5,3 milioni di triangoli in 3.300 pezzi; le immagini
  occupano 917 MB non compresse.
- Le regole costano poco: 0,03 ms a passo con sette avversari; ma una ricerca di
  percorso lunga in tutta la città ne chiede fino a 10 in un colpo solo.
- Per i passaggi del disegno: ADR 0006.

## L'avvio

Il menu in un secondo. A giocare, col centro da 52 secondi a 5–8, poi 4–6; con
una mappa larga da mai a 8–15, poi 6–10. Tabelle e perché: [ADR 0008](adr/0008-si-gioca-mentre-la-citta-arriva.md).
Nel log restano le righe per misurarlo: `map … of …` (si apre il menu),
`… triangles in … batches` (la città è letta), `one plays`, `the city is whole`.
Passo per passo: `GAME_MAP=… cargo test --release -p game-map --test package --
--ignored --nocapture what_the_start_costs`.

Da guardare: nei due secondi dopo un rientro lontano, in tutta la città, qualche
passo arriva a 10–17 ms (ricerche di percorso che non trovano la strada).
