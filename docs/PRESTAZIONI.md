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
