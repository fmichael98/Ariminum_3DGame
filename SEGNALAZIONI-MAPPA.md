# Segnalazioni per chi costruisce la mappa

Le scrive il gioco; le passa l'autore. Coordinate in pianta: est, nord, in
metri dall'origine della mappa. Qui non si corregge niente.

## Pacchetto del ramo `foto/centro-domus`, commit `df6c0154` (2/1/2027)

1. **«UV intere» non dice il posto.** `docs/PACCHETTO.md`, «Non far vedere che si
   ripete», punto 1, conta sulle UV intere; ma «UV vicine a zero» le riporta a zero
   pezzetto per pezzetto (100.000 per le lastre, 190.000 per i coppi), e applicando
   la regola com'è scritta lo stesso caso torna a ogni pezzetto. Il gioco le riconta
   all'avvio. Proposta: scriverlo nel documento, o tenere lo stesso intero per tutti
   i pezzi che si toccano.
2. **La tabella della regola non è nel pacchetto**, e nel documento mancano superfici
   che ci sono: `jointed_brick`, `travertine`, `roughcast`, `limestone`, i quattro
   porfidi. Il gioco le ha prese da `web/app.js`. Se il pacchetto porta un file
   `ripetizioni.json` come quello in `crates/map/data/`, si legge da solo.
3. **Due righe della tabella non cadono nei giunti** dell'immagine, e il giunto si vede
   doppio o sparisce: `sawn_slabs` (fuori di 1–2 punti su 1024, a righe alterne) e
   `wood` (la seconda tavola comincia a 0,1366, non a 0,124). Centri rimisurati qui:
   sawn_slabs 0; 0,1201; 0,25; 0,375; 0,4971; 0,625; 0,7549; 0,875 — wood 0,0006;
   0,1366; 0,2507; 0,3716; 0,4734; 0,5706; 0,6968; 0,798; 0,9005.
4. **Il ramo** in `pacchetto.json`: il gioco legge `ramo`, e lo scrive nel menu.

## `Rimini3D`, commit `857032a` (31/12/2026)

Piazza sull'Acqua si gioca e si vede bene. Niente di nuovo; valgono ancora i
punti qui sotto, muri mancanti compresi (stessi tre posti).

## `Rimini3D`, commit `3bf619d` (31/12/2026)

Provata con sei prove sulla città vera, tetti compresi: lasciati cadere su 198
tetti e fatti camminare, 195 finiscono bene.

1. **Mancano muri fra due case attaccate di altezza diversa**: dal tetto più
   basso si entra in quella più alta, perché lì non c'è né un ostacolo né una
   faccia disegnata. Trovati a est -174,8 nord -102,8; est -153,6 nord 72,7;
   est 10,3 nord -65,6. Il gioco ferma su ciò che è disegnato, ma lì non c'è
   niente.
2. **Comignoli e canne di `sui_tetti.json` non sono fra gli ostacoli**: il gioco
   si ferma sulla loro forma disegnata.

## `Rimini3D`, commit `f3de423` (31/12/2026)

Si legge e si gioca: cinque prove sulla città vera, 39 km in auto. Valgono
ancora le segnalazioni qui sotto.

## `Rimini3D`, commit `d767280` (31/12/2026)

Prima mappa presa dalla repo nuova: formato e nomi sono gli stessi, il gioco
non ha dovuto cambiare niente. Provata anche in auto: 69 partenze, 38 km di
strade seguite da `strade` in `luoghi.json`.

1. **«Parco 25 Aprile» non ha strade per auto entro 160 metri**: se è giusto
   così, niente da fare.
2. **Una strada per auto passa sulla loggia di Palazzo dell'Arengo**: senza
   nome, da est -145,1 nord 3,8 a est -149,1 nord 9,2. Lì il pavimento è a
   5,95 m, in cima ai gradini, e sopra c'è il soffitto: un'auto non ci arriva.
   In `luoghi.json` dovrebbe essere solo per chi va a piedi. Il gioco evita di
   partire da lì.

3. **Marmo e lastre alla stessa quota sul portico** intorno a est -200…-178,
   nord -34…-60, quota 6,08: 0,00 mm di differenza per una ventina di metri di
   bordo. Senza una regola il gradino sfarfalla. Lo stesso, in piccolo, in
   molti altri posti: `plaster` e `slabs` fra 0,1 e 3 mm ai piedi delle case,
   `porphyry` e `slabs` a 2 mm in piazza Cavour, `grating` e `plaster` a 4 mm
   nel borgo. Servono almeno 5 mm, o un ritaglio. Il gioco per ora alza di
   qualche millimetro ciò che rifinisce, dove coincide (`layers.rs`).
4. **Siepi e arbusti fermano chi cammina** (ostacoli di `foliage`, 528): per
   il gioco non devono. Qui già si attraversano.
5. **Richiesta dell'autore**: panchine, vasi e piante piccole da rompere o
   spostare. Serve che ognuno sia un nodo a sé, con nome o tipo e i suoi
   ostacoli riconoscibili.

## Commit `cce5c1d` (31/12/2026)

Niente di nuovo da segnalare. Prove fatte: 480.000 passi a caso per la città,
correndo, saltando e scavalcando, e chi cammina ha sempre qualcosa di disegnato
sotto i piedi; sei piazze e l'intera città giocabili. Dal parapetto di un ponte
ora si salta nel fiume: il gioco lo sa, non è un difetto. Restano le due del
commit `014eade`.

## Commit `a98f32a` (31/12/2026)

Niente di nuovo da segnalare. La patina (`stains`) si legge e si disegna come
dice il documento: velo trasparente, senza ombra, e non ferma i colpi. Le luci
sono 2.825. Restano le due del commit `014eade`.

## Commit `a8d3454` (31/12/2026)

Le due qui sotto valgono ancora: il documento dice sempre `righe`. Le luci
(`luci.json`, 1.894) si leggono bene e il gioco le usa tutte.

## Commit `014eade` (30/12/2026)

1. **Contratto e file non coincidono: `camminabile.json`, `liberi`.**
   `docs/PACCHETTO.md` dice che le righe di caratteri stanno in `righe`; nel
   file `righe` è un numero (916) e le stringhe stanno in `celle`. Il gioco
   legge `celle`. Da correggere il documento (se si corregge il file, cambia il
   formato).
2. **Il prato fino all'orizzonte sta dentro le zone.** Otto mesh di un
   triangolo solo (`o32s02_grass_earth`, `o19n14_…`, `o15s19_…`, `o15n18_…`,
   `e02s31_…`, `e02n30_…`, `e18s15_…`, `e31n01_…`) arrivano a ±7.013 est e
   ±6.916 nord, in zone lontane chilometri. Un motore che carica o scarta per
   zona, o che calcola l'ingombro della città, si confonde. Proposta: un nodo a
   parte, `orizzonte`. Inoltre a nord-est al posto del mare c'è prato.
