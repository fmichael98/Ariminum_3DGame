# 0011 — Le superfici non si ripetono: le stacca lo shader, con la regola della mappa

**2/1/2027. Lo chiede l'autore: «Dall'alto e da lontano il porfido ad archi si ripete […] Non le voglio», e la regola va
applicata «a tutti i materiali: anche tetti, mattoni, intonaci, lastre e asfalto».** (Lo 0010 è della versione per browser.)

## Contesto

Un'immagine copre da uno a sei metri e torna uguale. La mappa ha già deciso come non farlo vedere (il suo ADR 0023, e
`docs/PACCHETTO.md`, «Non far vedere che si ripete»): le regole e una tabella di misure lette sulle immagini. Lo fa lo
shader di chi disegna. Il gioco disegnava con i materiali di Bevy così come sono, e non ne faceva niente.

## Decisione

1. **Un materiale nostro sopra quello di Bevy** (`client/src/weave.rs`, `assets/shaders/trama.wesl`). Cambia solo da
   dove si leggono colore, rilievo e ruvidezza; luce, ombre, notte e pavimenti bagnati restano di Bevy. Nessuna immagine
   in più. Cinque modi, uno shader ciascuno: ferma, libera, a corsi, a tegole, a cubetti.
2. **Le misure stanno in un posto solo**, `crates/map/data/ripetizioni.json`, con i nomi del contratto e la fonte. Se un
   giorno il pacchetto porta un suo `ripetizioni.json` si legge quello. Una superficie che la tabella non conosce cambia
   solo di tono, piano. Ciò che è un pezzo solo (finestre, porte, insegne, fronde, sporco) resta com'era.
3. **Le ripetizioni si ricontano all'avvio** (`app/src/whole.rs`). La regola conta su UV che crescono lungo la strada;
   nel pacchetto invece ogni pezzetto connesso riparte da zero, e una strada ne ha centinaia: lo stesso caso
   tornerebbe a ogni pezzetto. Quelli che si toccano e mostrano lo stesso punto si rimettono in fila; da dove partono lo
   dice il posto in città, così due zone che non si conoscono vanno d'accordo. Solo per ciò che si conta: corsi, tegole, cubetti.
4. **Ciò che si sparge si sparge in metri**, nello spazio di chi lo porta: toni, chiazze e sporco vengono da un rumore
   sulla posizione e non sulle UV. Sui muri, sui tetti e sui piani passa da un pezzo all'altro senza tagli. Una panchina
   spinta via si tiene il suo, perché per lei il posto è nel suo sistema e non in quello della città.
5. **Si legge sempre coi gradienti di prima** (`textureSampleGrad`), o lungo i tagli compaiono righe sfocate. Il rilievo
   girato di un quarto si rigira indietro. Con la grafica alta le normali le scrive il passaggio prima: lo stesso shader
   lavora anche lì.
6. **Ciò che è più piccolo di un punto si spegne** nel suo valore medio: da lontano i pori e i cubetti sfarfallerebbero,
   e un muro cambierebbe tono avvicinandosi.
7. **Con «Grafica: Bassa»** le stesse trame, con meno punti letti due volte e senza le due grane più fini dello sporco.
8. **Si misura sull'immagine** (`client/src/swatch.rs`, `tests/ripetizione.rs`): si dipingono le superfici viste
   dall'alto, a 5 cm per punto, e si confronta ognuna con sé stessa spostata di una ripetizione. Nella CI la scheda video
   è finta (Mesa) e le immagini inventate; con `ARIMINUM_MAPPA` sono quelle vere.

## Il porfido ad archi

La regola è della mappa («Il porfido ad archi», ramo `foto/corso-nord-prova`, `6673cf3`) ed è applicata com'è scritta:
gli archi restano al loro posto e ogni cubetto della città ha la sua tinta. Su quale cubetto sta un punto lo dice
`porphyry_cubi.png`, che è nel pacchetto. Una differenza sola: le chiazze larghe si spargono sulla posizione e non sulle
UV, con gli stessi numeri, così non si tagliano dove la posa cambia verso.

**Con un pacchetto più vecchio** quel file non c'è, le immagini sono più chiare e non sono pianate: dove due archi si
toccano i giunti sono più fitti e la colonna è dal 5 al 6% più scura. Da lontano, quando un cubetto è più piccolo di un
punto, resta solo quello: ecco le strisce. Lì il gioco porta ogni colonna al colore di tutte mentre ci si allontana
(`levelled`) e mette le stesse chiazze. Le strisce non si vedono; da vicino gli stessi cubetti tornano ogni 6,4 metri.

## Quanto si ripete

1 = identica a sé stessa una ripetizione più in là, a 5 cm per punto. Immagini vere della mappa:

| | Prima | Dopo |
|---|---|---|
| Porfido ad archi, mappa `a7409ae` con la regola | 1,00 | 0,76 |
| Porfido ad archi, mappa `df6c0154` senza | 1,00 | 1,00 |
| Coppi | 1,00 | 0,43 |
| Mattoni | 1,00 | 0,24 |
| Intonaco | 1,00 | 0,08 |
| Lastre | 1,00 | 0,06 |
| Asfalto | 1,00 | 0,08 |

Le strisce del porfido si misurano a parte: quanto la colonna più scura di un arco è più scura della più chiara. Mappa
vecchia: dal 6,0% al 3,8% a 5 cm per punto, e da più lontano meno; mappa nuova: 2,7%, com'è la sua immagine.

Ciò che resta nei coppi, nei mattoni e nei cubetti è il passo dei giunti, che c'è anche in strada. Nel porfido resta
anche la tinta che i cubetti hanno già nell'immagine: a quella distanza quella nuova sta già svanendo, come vuole la
regola.

## Conseguenze

- Le letture di un punto sono 3 (colore, rilievo, occlusione con ruvidezza) e 6 dove due copie sfumano; prima 4, perché
  Bevy legge due volte l'immagine di occlusione e ruvidezza. Il porfido ne fa una in più (il cubetto). Il costo: [`PRESTAZIONI.md`](../PRESTAZIONI.md).
- Questi materiali non usano il modo senza legami di Bevy (*bindless*): un gruppo di chiamate per superficie, una
  sessantina, invece di poche.
- Chi cambia un'immagine con corsi sulla mappa deve rimisurare la tabella, o i tagli cadono in mezzo alle pietre.
- Le UV di corsi e tegole non stanno più tutte in 16 bit: 4 byte in più per vertice dove una zona supera 48 ripetizioni.
