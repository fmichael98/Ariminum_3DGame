# 0009 — Gli oggetti della strada: la città ferma è di tutti, ciò che si muove è della partita

**2/1/2027. Lo chiede l'autore: «La città che risponde» (punto 6 di `PIANO.md`), con GTA V come riferimento.**

## Contesto

Panchine, lampioni, sedie e cartelli erano triangoli della città, uguali ai muri. La mappa adesso li dà anche uno per
uno (`oggetti.glb`, `oggetti.json`) e dice solo fatti: che cos'è, quanto pesa, come sta a terra, quali righe degli
ostacoli e dei pavimenti sono sue. Ciò che succede quando li si urta lo decide il gioco.

Un oggetto che se ne va deve sparire per tutti: per chi cammina, per i colpi, per la camera, per gli avversari.

## Decisione

1. **`World` è la città più gli oggetti.** La città (`Walkable`, `Solid`, strade, luoghi) è una sola e condivisa: copiare
   un `World` non la copia. Gli oggetti (`things::Things`) ogni copia li ha per sé, e ricorda solo quelli che non sono
   più al loro posto. Chi chiede dove si passa lo chiede a `World`, non a `Walkable` e `Solid`, che sanno solo dei muri.
2. **Gli oggetti non sono nella città.** Le loro mesh in `citta.glb` si saltano, le loro righe di `camminabile.json` si
   tolgono. Un oggetto al suo posto ferma con quelle righe; spostato, ferma con la sua sagoma vista dall'alto. I colpi
   leggono i triangoli del suo modello, girati dov'è: due sedie uguali hanno gli stessi.
3. **Chi li muove è `Around`**, lo stesso dell'auto (ADR 0007): nel risolutore ci sono solo quelli dei quadrati vicini.
   Ciò che è avvitato o murato è un muro; ciò che è appoggiato è un corpo che dorme finché qualcosa lo tocca.
4. **Un palo cede prima dell'urto, non dopo.** A ogni istante si guarda che cosa l'auto sta per toccare. Conta solo la
   velocità **contro** l'oggetto: di striscio è poca. Sopra la soglia l'oggetto si stacca e prende la sua parte di
   velocità; poco sotto si piega e fa da muro; sotto è un muro e basta. Così non c'è mai un fotogramma in cui l'auto si
   ferma contro un palo che sta cadendo.
5. **Una tabella sola**: `crates/domain/src/things/manners.rs`. I numeri e come provarli: [`OGGETTI.md`](../OGGETTI.md).
6. **Un oggetto non ribalta l'auto.** Ciò che è sciolto la rallenta e la devia, mai la solleva. Ciò che pesa meno di
   35 kg non la sposta affatto. Se qualcosa la tiene ferma mentre spinge, dopo sette decimi ci passa attraverso.
7. **Si torna a posto di nascosto**: dopo dodici secondi fermo, e solo se né l'oggetto né il suo posto si vedono, da
   qualunque parte si guardi (o sono lontanissimi), e se lì non c'è nessuno.
8. **I percorsi degli avversari restano quelli della mappa intera.** Chi trova una sedia in mezzo la spinge, come fa chi
   gioca. Così un riquadro di percorsi non dipende da che cosa è già stato rotto.
9. **Il vetro su cui ci si appoggia è un oggetto**, fatto dal gioco: la mappa lo ha nella città (`pane`). Si taglia a
   tratti di un metro e mezzo, e ogni tratto si porta via il suo pezzo di ostacolo. Il vetro steso resta nella città: si
   segna e regge. Le vetrine no: dietro non c'è niente.

## Conseguenze

- Un pacchetto senza i due file funziona come prima: gli oggetti si vedono, fermano e non si muovono.
- Senza niente di sciolto intorno, i conti dell'auto sono gli stessi di prima, cifra per cifra: nel mondo di Rapier non
  entra niente di nuovo finché non arriva il primo oggetto.
- `Drive::step` e `Skirmish::step` non cambiano il mondo; dopo ogni passo va chiamato `settle`, che ci scrive ciò che è
  successo agli oggetti. Lo fa `Session`.
- Del disegno resta in memoria una copia delle siepi, e solo di quelle: servono a richiuderle.
