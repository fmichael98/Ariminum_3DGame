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
| Programma da scaricare | decine di MB (stima, non misurato) | 145 KB compressi (misurato, sotto) |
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
6. **`ariminum`** (`crates/server`, regole in `crates/server-core`): un programma
   solo che serve i file a chi ha un utente; scrive soltanto nella sua cartella
   (vedi sotto, versione 0.2.0).
7. **Tutto compresso in gzip, in anticipo**: in casa si entra senza HTTPS, e
   senza HTTPS i browser non accettano Brotli.

## Conseguenze

- Una partita nel browser non è ripetibile bit per bit come quella vera: dipende
  da quando arrivano le zone. Le regole sono le stesse, la città cresce.
- Oltre le zone scaricate i colpi non trovano niente, e sulla strada manca lo
  scalino di 12 cm dell'asfalto. La partita comincia solo quando le zone
  intorno ci sono.
- Le righe nuove nella tabella di `xtask`: `game-lite`, `game-browser`, `ariminum-core`, `ariminum`.
- Ogni modifica all'aspetto del gioco si vede in due posti.

## Utenti e mappa dal pannello (versione 0.2.0, 2/1/2027)

Chiesti dall'autore dopo aver avuto la 0.1.0, che aveva una password sola.

### Gli utenti

- Come nelle altre sue app: `admin` nasce all'installazione con la password data
  da SMonitor, e dal pannello crea gli altri. Qui però chi amministra gioca
  anche, e la prima password la inventa il server (nell'app delle foto è il nome
  utente): si vede una volta, e serve solo a sceglierne un'altra.
- **Un file** (`utenti.json`, riscritto tutto insieme, leggibile solo dal
  servizio) invece di SQLite: sono poche righe, le scrive un programma solo, e
  non serve una libreria in C.
- **Niente elenco delle sessioni**: il cookie porta nome, scadenza e una firma
  fatta con l'impronta della password. Password nuova, sospensione e rimozione
  chiudono tutto alla richiesta dopo.
- Ogni richiesta passa dallo stesso cancello (`Site::gate`); una prova chiede ogni
  indirizzo di amministrazione da fuori e da giocatore, e vuole 401 e 403.

### Quale zip

| | Il pacchetto vero (`rimini-mappa.zip`) | Uno già leggero, fatto da un flusso |
|---|---|---|
| Per l'autore | lo stesso file del gioco per Windows | un file in più, da un altro flusso |
| Il server | lo prepara lui: 33 s, picco 0,95 GB | lo copia |
| Ciò che si vede | un quarto di triangoli in più a piazza Tre Martiri (1,0 milioni) | come oggi |

**Il pacchetto vero.** Secondi e memoria sono ragionevoli, e quello leggero entra
comunque dalla stessa porta: è lo stesso formato. Si accetta anche lo zip che si
scarica da GitHub, con dentro quello vero e la sua impronta.

### Come si prepara

- Il server scrive lo zip a flusso in un file suo (2 GB al massimo, e solo se sul
  disco c'è posto), poi lancia **`cuoci`**, lo stesso programma che cuoce la città
  dello zip del gioco, con priorità 19. Se finisce la memoria si ferma lui: è il
  primo che il sistema sacrifica, e prima di cominciare guarda se ce n'è.
- **Dello zip non ci si fida.** I nomi dei file servono solo a cercare quelli del
  contratto e non diventano mai percorsi; niente si estrae. Di ogni file si legge
  al massimo quanto dichiara `pacchetto.json`, e l'impronta SHA-256 deve tornare.
- La mappa nuova vale quando è tutta pronta e ricontrollata: si cambia riscrivendo
  un file piccolo (`mappe.json`). Chi sta giocando continua: i nomi delle zone
  dicono che cosa c'è dentro, e si cercano in tutte le mappe che ci sono.
- Di quelle caricate restano quella in uso e quella di prima. Quella arrivata col
  gioco c'è sempre.

### Quando si aggiorna il gioco

Lo zip del gioco porta la sua mappa e non tocca quelle caricate. Prende il posto di
quella in uso solo se è **un altro commit e più recente**; e si può tornare
indietro. Di quella nello zip vale il giorno del commit, di quelle caricate il
giorno del pacchetto: nel dubbio vince ciò che ha caricato l'autore. Se una
versione nuova cambia il formato delle zone, quelle caricate vanno ricaricate: il
pannello lo dice.

## Misure

1/1/2027, mappa `857032a`, grafica Media, piazza Tre Martiri, 1280×720. Macchina
di GitHub **senza scheda video** (disegna il processore), zip installato con
`install.sh`, pagina aperta dall'indirizzo di rete senza HTTPS.

| | |
|---|---|
| Zip | 97 MB (SMonitor ne accetta 200) |
| Nucleo in WebAssembly | 361 KB, 145 compressi |
| Scaricato prima di giocare | 17 MB |
| Scaricato quando intorno c'è tutto | 46 MB |
| Dall'apertura della pagina a quando si gioca | 0,8 s, con il server sulla stessa macchina |
| Triangoli e pezzi disegnati | 0,8 milioni in 294 a piedi; 1,0 in 318 in auto |
| Lavoro della pagina per fotogramma | 5 ms a piedi, 8 in auto |
| Memoria di tutto il browser | 887 MB a piedi, 925 in auto; di queste le regole 72 |
| Un passo delle regole | 0,1 ms a piedi, 0,4 in auto |
| Una zona data alle regole | 1,6 ms di solito, 29 la più grande |
| Regole con la città intera in memoria | 221 MB |

**Non misurati**: i fotogrammi al secondo su un portatile vero (qui 4–7, il
processore fa da scheda video) e il tempo su una rete di casa: 17 MB a 100
Mbit al secondo sono circa un secondo e mezzo in più, per conto e non per prova.

Chi gira tutta la città tiene in memoria tutte le zone per i colpi: 150 MB in
più dei numeri qui sopra, oltre l'obiettivo di 1 GB. Se pesa, si tolgono le
più lontane.

Preparare una mappa (4 processori di GitHub, priorità 19):

| | Rimini di oggi, intera | finta Rimini larga (il centro tre volte) |
|---|---|---|
| Zip o cartella | 167 MB | 760 MB non compressi |
| Triangoli | 5,5 milioni | 16,6 milioni |
| Secondi (di processore) | 33 (38) | 93 (132) |
| Picco di memoria | 0,95 GB | 1,95 GB |
| Preparata | 119 MB | 312 MB |

Su un server di casa con due processori lenti si può contare su qualche minuto.
La Rimini larga vera non è stata provata, né a prepararla né a giocarci.

Che cosa hanno cambiato le misure rispetto all'idea di partenza: le zone
arrivano già ordinate per i colpi (ordinarle nel browser fermava l'immagine
fino a 180 ms); la lontananza è in due grane e gli alberi lontani sono palle
di foglie (da 1.100 pezzi a 320); sotto le zone vicine resta il suolo
grossolano, perché fra due lastre si vedeva il cielo.
