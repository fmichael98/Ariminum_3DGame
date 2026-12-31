# 0006 — Niente che mescoli i fotogrammi; la città su una tela

**31/12/2026. Dopo la prova dell'autore sul suo PC.**

## Contesto

In Alta il gioco usava l'antialiasing temporale (TAA). L'autore ha visto l'auto
lasciarsi dietro una scia, e il gioco «laggare» a 79 fotogrammi al secondo.

## Misure

Con il rendering software, 1280×720, notte, piazza Cavour, millisecondi per
passaggio: contano i rapporti, non i valori.

| | con TAA | senza |
|---|---|---|
| città | 469 | 367 |
| profondità | 295 | 226 |
| occlusione (SSAO) | 280 | 159 (qualità media) |
| ombre | 227 | 191 |
| antialiasing | 46 | 44 (SMAA) |
| luce del cielo | 72, a ogni fotogramma | 72, solo nei primi secondi |

Le lampade accese non pesano: con 30 invece di 80 è uguale.

## Decisione

- Niente TAA, DLSS o altro che usi i fotogrammi passati, finché tutto ciò che si
  muove non ha vettori di moto giusti e provati. In Alta: SMAA «ultra».
- Niente ombre di contatto: sono fatte per essere ripulite dal TAA.
- La città si dipinge su un'immagine (`canvas.rs`) grande quanto lo schermo o
  meno; una seconda telecamera la stende e ci scrive sopra a piena risoluzione.
  Quanto grande lo decide `game_app::pace` dal tempo della scheda video, a
  gradini, con pazienza: ogni cambio è un piccolo singhiozzo.
- Sincronia con lo schermo accesa, un fotogramma solo in coda.

## Conseguenze

I dettagli lontani tremolano un poco di più che con il TAA. Il DLSS, se verrà,
entra da qui: la tela è già il posto giusto.
