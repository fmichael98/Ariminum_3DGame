# Provare il gioco

Serve un PC con Windows, una scheda video che regga Vulkan o DirectX 12 (il gioco è pensato per una RTX 3070 Ti) e circa 4 GB di memoria libera.

1. Scompatta tutto lo zip in una cartella. Se dentro non c'è `rimini-mappa`, scompatta lì anche lo zip della mappa: `Ariminum.exe`, `assets` e `rimini-mappa` devono stare vicini.
2. Avvia `Ariminum.exe`. Windows può dire che non conosce il programma: «Ulteriori informazioni», poi «Esegui comunque».
3. La città si prepara in qualche secondo; poi c'è il menu.

Se si chiude senza dire niente, aprilo da un terminale con `Ariminum.exe --windowed --quality medium`.

## Che cosa si gioca

Tre modalità, nella prima riga del menu:

- **Guida libera**: tutta la città in auto, senza niente da vincere. Si parte dalla strada più vicina al luogo scelto.
- **Sparatutto**: con le armi. In «Avversari» scegli contro chi:
  - **Bersagli**: sagome ferme, e una prova a tempo di un minuto (è il vecchio poligono);
  - **Facili**, **Normali**, **Difficili**: avversari guidati dal computer. In «Scontro» scegli **Tutti contro tutti** (tu e nove avversari, vince chi arriva a 25) o **A squadre** (Borgo contro Marina, sei contro sei, a 50). Una partita dura al massimo cinque minuti; la zona di gioco arriva a 144 metri dal suo centro, il doppio di prima.
- **Esplora**: a piedi e in volo, senza armi e senza avversari.

Il luogo si sceglie con le frecce, **sulla mappa** («Scegli sulla mappa») o fra **i tuoi** («I miei luoghi»). **Tutta la città**, nello Sparatutto, vuol dire senza confini: gli avversari tornano sempre intorno a te. Di notte, o di giorno.

Il menu si usa con il mouse, con la tastiera o con il solo controller: croce o levetta per scegliere e cambiare, A per confermare, B per tornare indietro, LB e RB per passare da una pagina all'altra delle impostazioni.

### La mappa

**M** (View sul controller) apre la mappa intera in tutte le modalità; resta aperta, e il gioco aspetta. Nord è in alto; la freccia arancione sei tu, e il cono dice da che parte guardi.

| Tastiera e mouse | Controller Xbox | Che cosa fa |
|---|---|---|
| trascina, o W A S D | levette | sposta |
| rotella, o + e − | RT, LT | ingrandisce e rimpicciolisce, fino a tutta la città |
| clic, o Invio | A | mette la **destinazione**; sul suo segno, la toglie |
| Canc | X | toglie la destinazione |
| R, su un luogo | Y | riparte da lì |
| L | LB | salva dove sei fra i tuoi luoghi |
| M o Esc | B o View | chiude |

La destinazione è un rombo rosa sulla mappa, sulla minimappa (sul bordo, se è lontana) e nella città, con la distanza in linea d'aria. Quando arrivi a 12 metri sparisce.

### I tuoi luoghi di partenza

Mentre giochi: Esc, **Salva dove sono** (o L sulla mappa). Il gioco propone il nome della via; scrivi il tuo, o sceglilo lettera per lettera con il controller. Si salvano il posto, l'altezza e la direzione in cui guardi. In **I miei luoghi** si parte da lì, si rinominano e si tolgono; stanno anche fra i luoghi del menu e sulla mappa.

Sono in `C:\Users\IL TUO NOME\Ariminum\luoghi\miei-luoghi.txt`, con la destinazione: un file di testo che si può copiare.

## Comandi

| Tasto | Che cosa fa |
|---|---|
| W A S D | muoversi |
| Maiusc | correre |
| Spazio | saltare; tenuto premuto, un balzo fino a cinque metri. Un filo giallo sotto la vita dice quanta spinta resta: si vede solo mentre serve, e torna da sola in un paio di secondi a terra. Si sale su muretti, panchine e tetti |
| Ctrl | abbassarsi; in corsa, scivolare; in salto, tirare su le gambe e scavalcare |
| C | cannocchiale, finché si tiene; la rotella cambia l'ingrandimento |
| V | volo libero attraverso i muri: si va dove si guarda, Spazio sale, Ctrl scende. La **rotella** cambia la velocità (da 7 a 430 km/h), Maiusc la raddoppia. Ripremendo V si torna a cadere con la velocità che si aveva. Nessuno ti vede né ti colpisce |
| Mouse sinistro / destro | sparare / mirare |
| R | ricaricare |
| 1, 2, Q | cambiare arma |
| F | torcia |
| M | la mappa intera |
| Tab | classifica |
| E | dopo una partita: rivincita; contro i bersagli: prova a tempo |
| T | contro i bersagli: tornare al posto di tiro; in Esplora: tornare alla partenza |
| F3 | fotogrammi, costi, posizione in pianta, versione della mappa e del gioco |
| Esc | pausa, impostazioni, salva dove sono |

### In auto

Il controller Xbox basta collegarlo, anche a gioco aperto. Vale per la guida, per i menu e per la mappa; a piedi si gioca ancora con tastiera e mouse.

| Tasto | Controller Xbox | Che cosa fa |
|---|---|---|
| W | RT | gas |
| S | LT | freno; da fermi, retromarcia |
| W + S | RT + LT | sgommata: le ruote dietro girano a vuoto, con lo sterzo l'auto gira intorno al muso |
| A D | leva sinistra | sterzo |
| Spazio | A o RB | freno a mano |
| Maiusc, Ctrl | leva sinistra avanti, indietro | in volo: muso giù, muso su; lo sterzo inclina i fianchi |
| Mouse | leva destra | guardarsi intorno |
| X | R3 (leva destra premuta) | guardare dietro, finché si tiene |
| C | Y | visuale: da dietro, da lontano, dal cofano, dal posto di guida |
| F | X | fari |
| N | croce in su | un altro suono del motore: rombo leggero, registrato, boxer, sei cilindri |
| R | B | torna in strada: se ci si incastra o ci si ribalta. Ribaltata e ferma da tre secondi, torna sulle ruote da sola |
| M | View | la mappa intera |
| F4 | dalla pausa | **regola la guida** mentre si guida |
| F8 | LB tenuto e View | **qui c'è un problema**: tiene gli ultimi 20 secondi |
| Esc | Menu | pausa |

### Regolare la guida

**F4** apre un pannello a destra; intanto si continua a guidare con W A S D o con il controller. Tab cambia gruppo, le frecce (o la croce del controller, o il mouse sulle barre) scelgono e cambiano: l'auto cambia subito. In fondo:

- **Parti da**: «GTA» (quella di partenza), «Realistica», «Com'era»;
- **Salva con nome** e **Le mie**: le regolazioni che ti tieni;
- **Salva il file da mandare**: scrive `C:\Users\IL TUO NOME\Ariminum\regolazioni\da-mandare.txt`. È un file di testo di poche righe: mandaci quello.

### «Qui c'è un problema»

Appena succede qualcosa che non va, **F8**. Il gioco tiene gli ultimi 20 secondi e altri 3, e scrive sullo schermo dove: `C:\Users\IL TUO NOME\Ariminum\registrazioni\problema-001.txt`, poi 002 e così via. Mandaci il file: noi rifacciamo la stessa guida, identica. Dentro ci sono solo l'auto, i tasti, la camera e quanto andava veloce il gioco: niente di te né del tuo computer.

### La città che risponde

Con una mappa che ha gli oggetti uno per uno (dal 2/1/2027) sedie, tavolini, cassonetti, cartelli, lampioni, vasi e
ombrelloni si spostano, si piegano o si rompono, in auto, a piedi e con i colpi. A che velocità cede ognuno:
`docs/OGGETTI.md` nella repo del gioco. Con una mappa più vecchia stanno fermi.

### Se è lento, o va a scatti

- **Risoluzione** si sceglie in pixel: 1280 × 720, 1920 × 1080… fino a quella dello schermo. A schermo intero il monitor resta alla sua e il gioco disegna a quella scelta, così le scritte restano nitide; in finestra è la finestra a essere grande così.
- **Scala interna: Automatica** disegna meno pixel di quelli quando la scheda video non ce la fa e li rimette quando può. Si può anche fissare.
- **Sincronia schermo** accesa è più regolare; spenta risponde un attimo prima.
- **F3** dice fotogrammi, il più lento degli ultimi tre secondi, quanto lavorano scheda video e processore e quali passaggi costano di più: per una segnalazione, copia tutto.

Le **Impostazioni** si aprono dal menu e anche durante il gioco (Esc), in tre pagine: **Audio** (volume generale, motore, armi, ambiente, e quale motore), **Video**, **Comandi** (mouse e guida dell'auto, che si regola nel dettaglio con F4). Le barre si trascinano con il mouse, o si muovono tenendo premute le frecce, A e D, la croce o la levetta.

Restano salvate in `%APPDATA%\Ariminum\impostazioni.txt`.

Il menu si apre subito; in alto a destra dice quanta città è pronta. GIOCA si può premere anche prima: si entra appena c'è la zona di partenza, e il resto arriva mentre si gioca. Ciò che il gioco calcola della mappa resta in `%LOCALAPPDATA%\Ariminum\pronto` (pochi MB) e vale per le volte dopo: cancellare la cartella non fa danni, si rifà.

## Opzioni da riga di comando

`--quality low|medium|high`, `--windowed`, `--size 1920x1080`, `--vsync`, `--map CARTELLA`, `--now` (salta il menu), `--mode guida|esplora|tutti|squadre|poligono`, `--place "Piazza Tre Martiri"` (o uno dei tuoi), `--level bersagli|facili|normali|difficili`, `--hour notte|giorno`, `--seed N`.

Chi cade nel fiume va a terra e rientra; l'auto torna in strada.

## La minimappa

In alto a sinistra, girata come si guarda. L'arancione sei tu; azzurri i compagni; rossi gli avversari, per due secondi dopo che hanno sparato; il rombo rosa è la destinazione. Sotto c'è scritto dove sei e quanto manca.

## Che cosa ci serve sapere

- I numeri di **F3** in piazza Cavour e in piazza Tre Martiri, con la grafica alta e con la media.
- Se gli avversari sono troppo bravi o troppo scarsi: uno solo «facile» mette circa 15 secondi ad abbattere chi sta fermo allo scoperto, uno «normale» 5, uno «difficile» 2.
- Se gli spari e i passi suonano bene: qui nessuno li ha ancora ascoltati.
- La mappa intera: se zoom e trascinamento sono comodi con la rotella e con le levette, e se i nomi sono troppi o troppo pochi.
- Il balzo: se cinque metri sono giusti. Il volo: se uscendone la velocità che resta è quella che ti aspetti.
- Le risoluzioni sul tuo schermo, a schermo intero e in finestra: qui non c'è un monitor vero.
- I quattro volumi: se «motore», «armi» e «ambiente» hanno dentro i suoni che ti aspetti.
- Come si guida: una rampa presa forte (deve fare un salto solo), i marciapiedi, una frenata da 100, la sgommata, l'auto sul tetto. Se pesa troppo o troppo poco, se sterza o frena come ci si aspetta. Se il controller vibra e risponde: qui non ce n'è uno.
- Gli oggetti: se l'auto perde troppa o troppa poca velocità contro lampioni, cassonetti e vasi; se cadono in modo credibile; se i suoni degli urti sono giusti, perché qui nessuno li ha ascoltati; se con tanti oggetti in giro il gioco rallenta (F3).
- Dove ci si incastra, o dove si incastra un avversario: F3 dà est e nord, bastano quelli.
