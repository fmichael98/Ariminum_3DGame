# Provare il gioco

Serve un PC con Windows, una scheda video che regga Vulkan o DirectX 12 (il gioco è pensato per una RTX 3070 Ti) e circa 4 GB di memoria libera.

1. Scompatta tutto lo zip in una cartella. Se dentro non c'è `rimini-mappa`, scompatta lì anche lo zip della mappa: `Ariminum.exe`, `assets` e `rimini-mappa` devono stare vicini.
2. Avvia `Ariminum.exe`. Windows può dire che non conosce il programma: «Ulteriori informazioni», poi «Esegui comunque».
3. La città si prepara in qualche secondo; poi c'è il menu.

Se si chiude senza dire niente, aprilo da un terminale con `Ariminum.exe --windowed --quality medium`.

## Che cosa si gioca

- **Tutti contro tutti**: tu e sette avversari guidati dal computer; vince chi arriva a 25.
- **A squadre**: Borgo contro Marina, cinque contro cinque; vince chi arriva a 50.
- **Poligono**: bersagli, e una prova a tempo di un minuto.
- **Guida libera**: tutta la città in auto, senza niente da vincere. Si parte dalla strada più vicina al luogo scelto.

Ogni partita dura al massimo cinque minuti. Il luogo si sceglie dal menu: piazza Cavour, piazza Tre Martiri e gli altri posti con abbastanza spazio, oppure **Tutta la città**: si parte da un luogo a caso, senza confini, e gli avversari tornano sempre intorno a te. Di notte, o di giorno.

## Comandi

| Tasto | Che cosa fa |
|---|---|
| W A S D | muoversi |
| Maiusc | correre |
| Spazio | saltare; tenuto premuto, un balzo fino a quasi tre metri. Un filo giallo sotto la vita dice quanta spinta resta: si vede solo mentre serve, e torna da sola in un paio di secondi a terra. Si sale su muretti, panchine e tetti |
| Ctrl | abbassarsi; in corsa, scivolare; in salto, tirare su le gambe e scavalcare |
| C | cannocchiale, finché si tiene; la rotella cambia l'ingrandimento |
| V | volo libero attraverso i muri: si va dove si guarda, Spazio sale, Ctrl scende, Maiusc corre. Nessuno ti vede né ti colpisce |
| Mouse sinistro / destro | sparare / mirare |
| R | ricaricare |
| 1, 2, Q | cambiare arma |
| F | torcia |
| M | la mappa grande, finché si tiene |
| Tab | classifica |
| E | dopo una partita: rivincita; al poligono: prova a tempo |
| T | al poligono: tornare al posto di tiro |
| F3 | fotogrammi, costi e posizione in pianta |
| Esc | pausa, impostazioni, crediti |

### In auto

Il controller Xbox basta collegarlo, anche a gioco aperto; muove anche i menu. Per ora vale solo per la guida.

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
| M | View | la mappa grande, finché si tiene |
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

- **Risoluzione: Automatica** disegna meno pixel quando la scheda video non ce la fa e li rimette quando può; le scritte restano nitide. Si può anche fissare.
- **Sincronia schermo** accesa è più regolare; spenta risponde un attimo prima.
- **F3** dice fotogrammi, il più lento degli ultimi tre secondi, quanto lavorano scheda video e processore e quali passaggi costano di più: per una segnalazione, copia tutto.

In Impostazioni, **Guida dell'auto** sceglie fra le tre guide già pronte; il resto si regola con F4.

Le impostazioni (mouse, campo visivo, volume, grafica) restano salvate in `%APPDATA%\Ariminum\impostazioni.txt`.

Il menu si apre subito; in alto a destra dice quanta città è pronta. GIOCA si può premere anche prima: si entra appena c'è la zona di partenza, e il resto arriva mentre si gioca. Ciò che il gioco calcola della mappa resta in `%LOCALAPPDATA%\Ariminum\pronto` (pochi MB) e vale per le volte dopo: cancellare la cartella non fa danni, si rifà.

## Opzioni da riga di comando

`--quality low|medium|high`, `--windowed`, `--size 1920x1080`, `--vsync`, `--map CARTELLA`, `--now` (salta il menu), `--mode tutti|squadre|poligono|guida`, `--place "Piazza Tre Martiri"`, `--level facili|normali|difficili`, `--hour notte|giorno`, `--seed N`.

Chi cade nel fiume va a terra e rientra; l'auto torna in strada.

## La minimappa

In alto a sinistra, girata come si guarda. L'arancione sei tu; azzurri i compagni; rossi gli avversari, per due secondi dopo che hanno sparato.

## Che cosa ci serve sapere

- I numeri di **F3** in piazza Cavour e in piazza Tre Martiri, con la grafica alta e con la media.
- Se gli avversari sono troppo bravi o troppo scarsi: uno solo «facile» mette circa 15 secondi ad abbattere chi sta fermo allo scoperto, uno «normale» 5, uno «difficile» 2.
- Se gli spari e i passi suonano bene: qui nessuno li ha ancora ascoltati.
- Come si guida: una rampa presa forte (deve fare un salto solo), i marciapiedi, una frenata da 100, la sgommata, l'auto sul tetto. Se pesa troppo o troppo poco, se sterza o frena come ci si aspetta. Se il controller vibra e risponde: qui non ce n'è uno.
- Gli oggetti: se l'auto perde troppa o troppa poca velocità contro lampioni, cassonetti e vasi; se cadono in modo credibile; se i suoni degli urti sono giusti, perché qui nessuno li ha ascoltati; se con tanti oggetti in giro il gioco rallenta (F3).
- Dove ci si incastra, o dove si incastra un avversario: F3 dà est e nord, bastano quelli.
