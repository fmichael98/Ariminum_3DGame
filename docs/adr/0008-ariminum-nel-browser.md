# 0008 — Ariminum nel browser: nucleo in WebAssembly, disegno con three.js

**1/1/2027.** Proposta, con la prova più piccola che funziona (il numero 0007 è
del corpo dell'auto, nel ramo della issue 34).

## Contesto

L'autore vuole una versione leggera del gioco da aprire nel browser, servita
dal suo server di casa e installata con uno zip da SMonitor. Obiettivi: si
gioca entro 10 secondi su una rete di casa, 60 fotogrammi al secondo su un
portatile con grafica integrata, meno di 1 GB di memoria. Il gioco vero intanto
cambia (sta rifacendo la fisica dell'auto): la versione leggera non deve
restare indietro né copiare le regole.

## Strade guardate

| | Bevy compilato per il browser | Nucleo in WebAssembly + three.js |
|---|---|---|
| Regole | le stesse | le stesse: `game-domain` e `game-app` |
| Disegno | lo stesso codice, ma con ciò che WebGL2 permette | da scrivere, in piccolo |
| Mappa | tutta insieme: 368 MB di `citta.glb`, 917 MB di immagini aperte | a zone, a mano a mano |
| Memoria | sopra l'obiettivo già con le sole immagini | si sceglie quanta città tenere |
| Programma da scaricare | decine di MB (stima, non misurato) | sotto 1 MB (misurato, sotto) |
| Quando il gioco cambia | si ricompila, e si riguarda tutto | si ricompila; la pagina cambia solo se cambia ciò che si vede |

Scartata anche l'anteprima di Rimini3D (`web/`): cammina con regole riscritte in
JavaScript, e non è il gioco.

## Decisione

1. **`game-browser`** (`crates/browser`): adattatore che compila per `wasm32`.
   Comandi dentro (un elenco di numeri), stato ed eventi fuori (JSON), passi a
   tempo fisso contati lì. Nessuna regola nella pagina.
2. **`game-lite`** (`crates/lite`): il formato delle zone e chi lo cuoce a
   partire dal pacchetto **leggero** della mappa (`--leggera`: fronti piatti,
   texture a 512). È un formato nostro, rifatto a ogni pacchetto: non è un
   contratto con nessuno.
3. **Una zona si scarica una volta e serve a due cose**: il browser la disegna e
   il nucleo ci mette i colpi. `World::grow` aggiunge triangoli a partita in
   corso. Chi si muove è comunque fermato da `camminabile.json`, che c'è tutto
   dall'inizio.
4. **Due livelli**: vicino la zona com'è; lontano una copia semplificata, di un
   colore per vertice, in una mesh sola.
5. **La pagina** (`lite/pagina`): TypeScript, three.js per il disegno, React e
   shadcn per menu e impostazioni. Librerie fissate da `package-lock.json` e
   messe nel pacchetto: niente CDN.
6. **`ariminum`** (`crates/server`): un programma solo che serve i file, con una
   password e una sessione firmata; non scrive niente sul disco.
7. **Tutto compresso in gzip, in anticipo**: in casa si entra senza HTTPS, e
   senza HTTPS i browser non accettano Brotli.

## Conseguenze

- Una partita nel browser non è ripetibile bit per bit come quella vera: dipende
  da quando arrivano le zone. Le regole sono le stesse, la città cresce.
- Oltre le zone scaricate i colpi non trovano niente, e sulla strada manca lo
  scalino di 12 cm dell'asfalto. La partita comincia solo quando le zone
  intorno ci sono.
- Le righe nuove nella tabella di `xtask`: `game-lite`, `game-browser`, `ariminum`.
- Ogni modifica all'aspetto del gioco si vede in due posti.

## Misure

Da riempire con il primo giro vero.
