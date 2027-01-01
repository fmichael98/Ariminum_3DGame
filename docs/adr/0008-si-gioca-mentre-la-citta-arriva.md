# 0008 — Si gioca mentre la città arriva; ciò che si calcola si calcola una volta

**01/01/2027. Dopo che l'autore ha chiesto un avvio più rapido.**

## Contesto

Prima di mostrare il menu il gioco preparava tutta la città: 52 secondi col
centro, e con una mappa larga (8 × 9,6 km) non ci arrivava mai. Misurato, il
tempo andava quasi tutto in lavori fatti su un core solo, o fatti e non
serviti:

| secondi, su 4 core senza scheda video | centro | larga |
|---|---|---|
| percorsi a piedi di tutta la città | 41 | oltre 1.400 |
| facce alla stessa quota (`layers`) | 7,7 | 14,8 |
| tangenti, per il rilievo | 2,9 | 12,7 |
| pianta (`chart`) | 3,7 | 120 |
| immagini | 2,4 | 2,4 |
| piazze con posto per uno scontro | 0,8 | 23 |

## Decisione

1. **Prima si toglie il lavoro, poi si conserva.** I percorsi si camminano a
   riquadri intorno a chi gioca (`nav::Footpaths::follow`), e un riquadro lungo
   in più passi; non c'è più una rete di tutta la città. Le tangenti si
   calcolano faccia per faccia (`tangents`) invece che con MikkTSpace: su muri e
   pavimenti il risultato è lo stesso, e una prova lo confronta con quello del
   motore. `layers`, `chart` e `arenas` lavorano a pezzi, su tutti i core.
2. **Il menu appena si sa che mappa è.** `CitySource::glimpse` legge solo nomi,
   luoghi e impronta. La città si legge e si veste dietro il menu, su tutti i
   core meno uno.
3. **Prima ciò che è vicino.** La città è divisa in lotti di 160 metri
   (`errands`). Chi lavora chiede il prossimo dicendo dove sono gli occhi
   adesso: il luogo scelto nel menu, poi chi gioca. Si entra quando ci sono i
   250 metri intorno; il resto passa alla scheda video un po' per fotogramma.
4. **Ciò che si calcola della mappa si tiene** (`kept`, porta `Larder`): pianta,
   piazze, facce da alzare. Pochi MB in `%LOCALAPPDATA%\Ariminum\pronto`, in una
   cartella che ha per nome l'impronta della mappa e la versione del formato
   (`kept::FORMAT`, da alzare se cambia il modo di calcolare). Un file rovinato,
   vecchio o che non si può scrivere è come se non ci fosse.

Non si tengono i pezzi già vestiti: dopo il punto 1 vestirli costa meno che
rileggerli dal disco, e sarebbero un GB.

## Misure

Macchine uguali di GitHub (4 core), disco freddo, secondi dall'apertura del
programma, in due giri: la stessa prova cambia anche di metà da una macchina
all'altra. La scheda video la fa il processore: sul PC di chi gioca sarà più
svelto.

| | menu | si gioca | tutta la città |
|---|---|---|---|
| centro, prima | 52 | 52 | 52 |
| centro, prima volta | 1,0–1,2 | 5,4–8,2 | 11–15 |
| centro, le altre | 0,9 | 3,8–5,8 | 6–10 |
| larga, prima | mai | mai | mai |
| larga, prima volta | 1,0 | 8,5–15 | 24–31 |
| larga, le altre | 0,9 | 6,3–9,8 | 19–26 |

Con la mappa larga metà dell'attesa è leggere 700 MB da un disco freddo.

## Conseguenze

- A pezzi o tutto insieme, calcolato o riletto, il risultato è identico: lo
  controllano le prove di `nav`, `layers`, `errands`, `kept` e `city`.
- Entrando subito, per qualche secondo ciò che è oltre i 250 metri può comparire
  sotto gli occhi.
- Una cattura aspetta la città intera: le schermate restano confrontabili.
- Finché la mappa non è stata guardata tutta (pochi secondi, solo la prima
  volta) il menu elenca anche i luoghi senza posto per uno scontro.
- La prima volta, premendo GIOCA subito, la pianta nell'angolo compare qualche
  secondo dopo la città.
