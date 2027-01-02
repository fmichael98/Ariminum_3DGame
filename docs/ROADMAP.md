# Che cosa è fatto

La memoria del lavoro. **Ciò che resta sta nelle
[issue](https://github.com/fmichael98/Ariminum_3DGame/issues)**, divise per tappa
([`PIANO.md`](PIANO.md)).

## Dopo la seconda prova dell'autore (31/12/2026)

- [x] Niente scie: via l'antialiasing temporale e le ombre di contatto (ADR 0006)
- [x] Un quarto di lavoro in meno per la scheda video in Alta; il cielo si calcola una volta sola
- [x] Risoluzione automatica (`app::pace`, `canvas`), sincronia accesa, F3 con i costi
- [x] Auto: sterzo più pronto (`HOLD`, `LOCK`), più veloce avanti e indietro
- [x] Camera dell'auto alta e ferma dietro; una levetta consumata non la fa più girare
- [x] Modello dell'auto con le sue curve vere, trasparente sulla vernice, ombra a terra
- [x] Motore rifatto: scoppi in un tubo, cinque regimi
- [x] Siepi e arbusti attraversabili a piedi e in auto
- [x] Superfici alla stessa quota: una regola dice chi sta sopra
- [x] Armi: ottica aperta, caricatore da 60, mano sinistra che sembra una sinistra, metà tremolio, pistola precisa dal fianco
- [x] Suoni di vuoto, caricatore e cambio arma da registrazioni CC0 (`scripts/suoni_armi.py`)
- [x] Nessuno rientra alle spalle di chi gioca (`TOO_NEAR`, `AT_THE_BACK`)
- [x] In pausa si ferma il tempo, e con lui tutto (`flow::hold_the_time`)
- [x] Balzo più lungo, con una riserva che si ricarica a terra e una barra
- [x] Tabellone: kills e deaths. Minimappa chiara di giorno

## La lista dell'autore (2/1/2027)

- [x] Tre modalità: Guida libera, Sparatutto, Esplora; i bersagli, fermi, sono il livello più basso degli avversari
- [x] Mappa intera con M: resta aperta, zoom, trascinamento, nomi, destinazione (`app::view`, `app::signs`, `worldmap`)
- [x] Luoghi di partenza propri e destinazione, in un file dell'utente (`app::atlas`, `marks`, `naming`)
- [x] Volo a velocità regolabile, che si conserva uscendo; balzo di cinque metri
- [x] Zona dello Sparatutto a 144 m dal centro, con dieci e dodici giocatori perché ci si incontri ancora
- [x] Elenco delle armi a destra
- [x] Impostazioni anche in pausa, a schede; quattro volumi; risoluzione in pixel; cursori veri
- [ ] Giocare a piedi con il controller

## 1. Le fondamenta

- [x] Progetto, regole, CI
- [x] Leggere il pacchetto della mappa (formato 1)
- [x] Camminare, correre, saltare, abbassarsi, scivolare
- [x] Colpi sui triangoli, con la materia

## 2. Il poligono (modalità di prova)

- [x] La mappa in Bevy, un'arma in mano, bersagli, segni per materia, suoni, prova a tempo
- [x] Scavalcare: in salto Ctrl tira su le gambe; con il balzo si passano due metri e mezzo (`body`)
- [x] Si sta su tetti, muri, panchine: là reggono i triangoli disegnati (`World::stance`), e fermano anche muri e comignoli disegnati (`past_drawn_walls`)
- [x] Volo libero (V), cannocchiale (C e rotella)
- [x] Menu e impostazioni: mouse, campo visivo, volume, grafica; salvate in un file dell'utente (`ports::Drawer`)
- [x] La notte, con le luci della mappa; il giorno si sceglie dal menu
- [x] Modelli dettagliati per armi e mani, fatti da noi con Blender (`scripts/armi.py`); quelli di `models.rs` restano in mano agli altri
- [x] Passi e colpi veri (Kenney, CC0)

## 3. Prestazioni e luce

- [x] Superfici alla stessa quota: chi rifinisce si alza di un pelo dove coincide (`layers`), senza spinte di profondità
- [x] Dettagli piccoli (persiane, ringhiere) disegnati solo da vicino
- [x] Le superfici non si ripetono: la regola della mappa nello shader, misurata sull'immagine (ADR 0011)
- [x] Il porfido ad archi: una tinta per cubetto, con la regola della mappa; con un pacchetto più vecchio solo niente strisce
- [x] Versione di mappa e gioco nel menu, in pausa e con F3
- [x] Avvio veloce: il menu subito, prima la zona di partenza, il resto mentre si gioca, ciò che si calcola si tiene (ADR 0008)

## 4. Giocare contro qualcuno

- [x] `Mode` in `Session`: poligono e scontro (`skirmish`)
- [x] Corpi colpibili, vita, rientro lontano dai nemici (`fighter`)
- [x] Percorsi a piedi per chi non è umano (`nav`)
- [x] Avversari guidati dal computer (`mind`): vedono, sentono, si riparano, sbagliano come una mano che trema
- [x] Personaggio 3D animato (`people`)
- [x] Tutti contro tutti e a squadre, tre difficoltà, menu, tabellone
- [x] Tutta la città come campo (`skirmish::Field::City`): i percorsi si camminano intorno a chi gioca
- [x] Balzo tenendo Spazio
- [x] Minimappa disegnata dai triangoli della città (`chart`), grande con M
- [x] Interfaccia ridisegnata: menu, punti, vita, colpi, cronaca
- [x] Avversari meno infallibili, dopo la prima prova: `Level::skill` e `Level::damage` in `mind.rs`; un test dice quanto dura chi sta fermo


## 6. Le altre modalità

- [x] Guida libera (`car`, `drive`, `streets`): un'auto, tutta la città, tastiera e controller Xbox, quattro visuali
- [x] Guida rifatta sul modello di GTA: mani che ci mettono il loro tempo, presa che non finisce, controsterzo da solo, cambio che sale presto se si va piano; i test in `car.rs` dicono di quanto
- [x] Quattro voci per il motore, da suoni liberi, che si cambiano guidando (`engine`, `scripts/suoni_motore.py`)
- [x] Sterzo che risponde subito e frenata dritta: i freni si dividono per il peso, le ruote dietro tengono anche col muso giù, zona morta sulla leva, ruote che si vedono girate
- [x] L'auto è un corpo vero: cade, si ribalta, rotola e torna sulle ruote (`around`, ADR 0007); una rampa è un salto solo, 40 cm si salgono, 100–0 in meno di 30 m
- [x] Sgommata sul posto con freno e gas, perno sull'asse davanti; fumo dalle gomme
- [x] Camera dell'auto morbida con levetta e mouse; R3, o X, guarda dietro
- [x] Secondo giro sulla guida: freni a pressione, motore con coppia e marce vere, curve legate alla presa, peso basso; «Tenuta in curva» nelle impostazioni (`docs/GUIDA.md`)
- [x] Camera dell'auto rifatta e provata fotogramma per fotogramma (`app::chase`); auto alle misure vere, 185 km/h al massimo
- [x] Terzo giro: la guida si regola mentre si guida (F4), un problema si registra e si riguida identico (F8), sterzo, gomme, derapata, carrozzeria e camera rifatti, guidatori finti con mani umane (`docs/GUIDA.md`)
- [ ] Valori di partenza scelti con le regolazioni e le registrazioni dell'autore

## 7. La città che risponde

- [x] Gli oggetti della mappa si spostano, si piegano, si rompono: una tabella sola per tutti (`things::manners`, ADR 0009, `OGGETTI.md`)
- [x] Lampioni che cadono e si spengono, ombrelloni su cui si cammina, cassonetti che si spingono, vasi e parapetti di vetro in pezzi
- [x] Siepi che si aprono e rallentano anche chi cammina
- [x] Tornano a posto quando nessuno li vede; mezz'ora di guida fra duecento oggetti senza che niente voli, tremi o blocchi l'auto
- [ ] Vetrine dei negozi: dietro non c'è ancora un interno
