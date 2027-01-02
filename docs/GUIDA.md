# Come si guida, e perché

L'autore vuole una guida «come GTA»: pronta, con un peso che si sente, facile
finché si guida piano e spettacolare quando si esagera. Qui c'è che cosa
abbiamo ripreso, con quali numeri, e da dove viene la descrizione. Il modello,
i numeri e il codice sono nostri: dalle fonti viene solo **come si comporta**.

I numeri stanno in `crates/domain/src/car.rs` e in `car/` (`springs`, `tyres`);
il corpo che cade e rotola è in `around.rs` ([ADR 0007](adr/0007-il-corpo-dell-auto.md));
la camera è in `crates/app/src/chase.rs`, e `client/src/chase.rs` la mette dove dice.

GTA V è il riferimento per **come si sente** la guida e per la camera; le misure
dell'auto vera sono la base dei **numeri**. Dove si contraddicono, qui c'è scritto
che cosa si è scelto.

## Che cosa si è ripreso

| Comportamento | Da noi |
|---|---|
| Le molle frenano in modo **diverso** quando entrano e quando escono: chi atterra affonda e non rimbalza | `GOES_IN` 11, `COMES_OUT` 24 (critico: 26); in fondo c'è un fermo che restituisce poco |
| La corsa delle molle ha un limite sopra e uno sotto, e una barra lega le due ruote dello stesso asse | `TRAVEL`, `STOP`, `BAR` |
| La presa ha un **picco** a pochi gradi e cala quando si scivola | `STIFF`, `SHAPE`: picco a 8°, poi quattro quinti |
| La velocità massima è dove la spinta pareggia l'aria | `TORQUE`, `GEARS`, `DRAG` |
| Il freno a mano prende solo le ruote dietro, che strisciano e non tengono più la linea | `LOCKED`, `SWINGS` |
| Lo sterzo gira meno quanto più si va forte, e nelle sbandate controsterza da solo | `roundest`, `INTO_SLIDE` |
| **Freno e gas insieme**: le ruote davanti ferme, quelle dietro girano a vuoto e fumano; con lo sterzo il muso fa da perno | `BURNS_*`, `PIVOTS` 2,9 rad/s, `HELD` |
| Lo stesso pedale frena e poi fa retromarcia; lasciando il gas il motore trattiene | `feet`, `HOLDS` |
| In volo le mani fanno ancora qualcosa | `FLIES`: muso con la levetta avanti e indietro (Maiusc e Ctrl), fianchi con lo sterzo |
| Tenendo premuta la levetta destra si guarda dietro, e lasciandola si torna avanti, di colpo | `Eyes::behind`, anche con X |

## L'auto vera di riferimento

Il modello è una RAV4 del 2000: 150 CV, 0–100 in 10,6 s. Con quel motore le
strade del centro non bastano mai. Il gioco le mette quello di una 4×4 compatta
degli stessi anni, la Subaru Forester 2.5 XT: 1.445 kg, 320 Nm, 210 CV.

| | Forester 2.5 XT | prima | adesso |
|---|---|---|---|
| 0–50 km/h | 1,3 s (fino a 48) | 2,1 s | 1,7 s |
| 0–100 km/h | 5,3 s (fino a 97) – 6,3 | 4,8 s | 5,6 s |
| 80–120 km/h | — | 3,1 s | 4,3 s |
| 0–160 km/h | 15,0 s | 11,6 s | 14,8 s |
| velocità massima | 208 (limitata) – 228 km/h | 220 dopo 30 s, e sale | 183, limitata |
| spinta a 10, 80, 120, 160 km/h | — | 7,4 · 4,8 · 2,9 · 1,8 m/s² | 9,0 · 3,8 · 2,3 · 1,2 m/s² |

La velocità massima è quella della RAV4 vera, 185 km/h (`GOVERNED`): di più non
serve a nessuna strada, e in alto l'auto spingeva troppo. L'accelerazione invece
resta quella della Forester e non i 10,6 s della RAV4: l'autore la vuole pronta da
fermo, e nelle strade del centro con 150 CV non si arriverebbe mai a cambiare.

Il contachilometri dice la strada che si fa davvero: lo prova
`the_speed_it_says_is_the_road_it_makes`. Le ruote che girano a vuoto non contano.

Il motore ha una curva di coppia (`TORQUE`), cinque marce vere (`GEARS`) e una
frizione che slitta alla partenza. A ogni cambio non spinge niente per due
decimi, poi riprende.

## Le misure

Il modello era un poco più piccolo del vero. Adesso coincidono il modello
(`scripts/auto_misure.py`), il corpo per gli urti e le ruote; lo controlla
`crates/map/tests/auto.rs`.

| metri | prima | adesso | RAV4 5 porte 2000 |
|---|---|---|---|
| lunghezza | 4,22 | 4,25 | 4,20–4,26 |
| larghezza, senza specchi | 1,75 | 1,785 | 1,735–1,785 |
| altezza | 1,64 | 1,71 | 1,705–1,71 |
| passo | 2,44 | 2,49 | 2,49 |
| carreggiata | 1,48 | 1,51 | 1,495–1,525 |
| raggio delle ruote | 0,331 | 0,35 | 0,356 (215/70 R16, scariche) |

Una persona del gioco è alta 1,80: il tetto le arriva alla fronte.

## Un conto solo per aderenza, freni e ribaltamento

La gravità del gioco è 14 m/s² (vedi sotto), quindi **un «g» del gioco vale 1,43
di quelli veri**. Presa, freni e peso si misurano tutti in quella scala: è la
stessa proporzione che c'è in un'auto vera fra frenare, girare e ribaltarsi.

- Le gomme tengono per quanto peso portano in quell'istante (`carries`), un po'
  meno quanto più sono cariche (`TIRED`) e più si va forte (`SLOWLY`, `QUICKLY`).
- Chi chiede insieme freno e sterzo ha un po' dell'uno e un po' dell'altro.
  Dietro il freno cede per primo: la coda resta al suo posto.
- Un controllo di stabilità come quello delle auto vere (`OBEYS`, `HELD_BACK`)
  corregge poco: a tenere l'auto sono le gomme.

## Frenare

La pressione segue il piede in un decimo di secondo (`SQUEEZES`, `PRESSURE`): con
un grilletto si frena quanto si chiede, con un tasto c'è comunque una rampa.
Due terzi vanno davanti e il muso scende di due gradi. Dove le ruote si
bloccherebbero la pressione si allenta e torna nove volte al secondo
(`PULSES`; il controller trema un poco). Negli ultimi tre metri al secondo il
piede cede e l'auto si ferma senza strappo (`EASES`).

Da 100 a 0: 28,4 m prima, 27 m adesso. Prima la frenata era un gradino: 13,6
m/s² dal primo all'ultimo istante.

## Girare

A volante tutto girato le ruote davanti arrivano poco oltre il punto in cui la
gomma tiene di più (`PEAK`, `BEYOND`): si gira stretto quanto le gomme
permettono, mai meno, e al limite è il muso ad allargare. Lasciato, il volante
torna da solo, prima se le gomme lavorano (`HANDS_BACK`).

Quanto tengono di lato si sceglie in Impostazioni, **Tenuta in curva**:

| raggio a volante tutto girato, poco gas | prima | Generosa (di partenza) | Vera | v²/(µ·g), Generosa e Vera |
|---|---|---|---|---|
| 30 km/h | 3,7 m | 3,3 m | 7 m | limite dello sterzo · 5 |
| 50 km/h | 9 m | 6 m | 14 m | 8 · 14 |
| 80 km/h | 21 m | 18 m | 37 m | 21 · 37 |
| 110 km/h | 38 m | 37 m | 71 m | 40 · 71 |
| 130 km/h | 54 m | 53 m | 100 m | 56 · 101 |
| accelerazione di lato | 2,4 g veri | 2,2 g veri | 1,3 g veri (0,9 del gioco) | |

Il raggio è misurato dopo 0,9 s, quando l'auto ha già perso un po' di velocità.
«Vera» è una buona auto sull'asfalto asciutto: µ da 1,0 a 0,9, meno quanto più
si va forte. «Generosa» è µ 1,7: più di così, a questa altezza del peso, in
piano ci si ribalterebbe. Oltre i 110 km/h quindi non gira più stretta di prima:
era già a più del doppio di un'auto vera. Ci guadagna sotto, e sollevando il
piede.

## Il peso

Con la gravità vera un'auto che corre il doppio del normale resta in aria il
doppio, e sembra galleggiare. Per questo l'auto pesa di più: `HEAVY` = 14 m/s²
invece di 9,81, **sempre**, a terra e in volo, così l'energia torna. Appena
staccata dal suolo è tirata giù ancora un poco (`HUGS`): le ruote restano
sull'asfalto sopra un dosso e lo lasciano solo da una rampa vera.

## Gli ostacoli piccoli

Una ruota non vede un cordolo come un muro. Sente ciò che ha davanti lungo il
proprio arco (`FEELS`) e comincia a salire prima di arrivarci; sale su tutto
ciò che non supera 40 cm (`CLIMB`), cordoli, gradini, bordi di aiuole, e ogni
metro salito costa un po' di velocità. Più in alto è un muro.

## Ribaltarsi

Un'auto si ribalta quando la spinta di lato supera mezza carreggiata diviso
l'altezza del peso. Per la RAV4 vera quel numero è 1,22; qui il peso sta a 40 cm
(`WEIGHT_AT`) e il numero è 1,89, perché le gomme tengono più di quelle vere.

- **In piano scivola e non si ribalta**, a qualunque velocità: le gomme cedono
  prima. Lo controlla anche il compilatore (in fondo a `tyres.rs`).
- **Un cordolo la ribalta.** Una ruota trascinata di traverso contro un bordo si
  ferma lì, in basso, e il resto prosegue (`trip`): a 30 km/h si
  inclina e ricade, a 40 si alza e di solito ricade, a 60 resta sul fianco, a 80
  può fare un giro intero.
- **Sul fianco** ricade sulle ruote finché il peso è sopra di loro: fino a 62° di
  conto, 65 alla prova, perché tocca il bordo esterno delle gomme.
- **Mentre rotola nessuno la guida.** Prima i tasti continuavano a spingerla, e
  sembrava rotolare a caso. Sterzo e pedali la dondolano solo da quasi ferma
  (`ROCKS_BELOW`). La lamiera che striscia la frena (`SCRAPES`, `CRUMPLES`).
- L'inerzia è diversa nelle tre direzioni (`INERTIA`): rollare costa un terzo
  che beccheggiare o girare, come nelle auto misurate.

Dopo tre secondi ferma torna sulle ruote lì vicino. R (o B) la rimette in strada
subito.

## Sgommare sul posto

Freno e gas insieme, da fermi: le ruote davanti restano dove sono e la coda gira
intorno. Anche con il freno a mano al posto del freno, per chi ha quell'abitudine.
In un giro intero il punto fra le ruote davanti si sposta di 5 cm su asfalto,
lastre e ghiaia, 17 sulla terra; il centro dell'auto fa un cerchio di 2,5 m.

Era già così. Sembrava il contrario perché la **camera** seguiva il centro
dell'auto e girava insieme a lei: si vedeva girare la città, non l'auto.

## La camera

Le fonti su GTA V sono di chi gioca e di chi lo modifica, non di chi l'ha fatto.
Dicono: piano la camera è libera e non si ricentra, prendendo velocità insegue
l'auto sempre più decisa; mossa a mano torna dopo un momento. Così è adesso.

| Difetto trovato | Causa | Rimedio |
|---|---|---|
| Girava senza fine | sgommando inseguiva il muso a 2,9 rad/s | mentre l'auto gira su sé stessa la camera sta ferma, arretra un poco, e al centro ci sono le ruote davanti (`pivot`) |
| Girava da sola | una levetta consumata o un tavolo che trema contavano come una mano | una mano si riconosce da quanto si è mossa (`TOUCHED`, `MOVED`) |
| Restava spostata | tornava solo sopra 11 km/h, misurati lungo l'auto | torna appena si guida o si dà gas, prima se si va forte (`come`); da fermi resta dove la si mette |
| Decentrata | in curva l'auto è vista di sbieco, e a mano la camera non tornava | dritti e da fermi lo scarto è zero, e lo era; in curva, dove si vede soprattutto la coda, si guarda un poco dietro il centro: al massimo il 4% di mezzo schermo, poi zero. A mano adesso torna |
| Troppo lontana | 6,6 m, e in velocità 22% di campo in più | 5,5 m e 10%: da fermo l'auto occupa il 25% della larghezza invece del 19%, a 50 km/h il 24 invece del 18, a 130 il 21 invece del 14 |
| Il campo «respirava» | seguiva la velocità istante per istante | la segue con calma (`FEELS`) |
| Scatti fra i muri | entrava in fretta a ogni sporgenza, e per qualche istante dentro il muro | sente prima ciò che sta per mettersi in mezzo, lascia passare pali e tronchi, aspetta prima di riallontanarsi, e nel muro non entra mai |
| Nelle inversioni girava per la via lunga | l'angolo saltava passando per 180° | continua dalla parte da cui stava girando |
| Rimessa in strada, attraversava la città | non sapeva di essere stata spostata | ci si trova subito dietro |

**Retromarcia.** Una manovra breve non muove la camera. Dopo un secondo e mezzo
all'indietro guarda dove si va, e appena si riparte torna avanti. Le fonti su GTA
non dicono come fa: è quello che serve per non guidare alla cieca.

**In derapata** guarda più dove va l'auto che dove punta. Nel testacoda no: lì
guarda di nuovo il muso.

Le prove guidano davvero un'auto su diciannove strade e misurano ogni
fotogramma, a 30, 60, 144 al secondo e con qualcuno da un decimo di secondo
(`chase/tests.rs`). I limiti accettati sono scritti lì. Nel centro vero, 46
minuti di guida automatica: c'è qualcosa fra gli occhi e l'auto lo 0,4% del
tempo, quasi sempre un palo; mai sotto terra.

## Prima e dopo

«Prima» è misurato sul codice di prima; «adesso» è il limite che le prove di
`car/tests.rs` controllano a ogni giro, su Linux e su Windows:

| | Prima | Adesso |
|---|---|---|
| Rampa di un metro e mezzo a 80 km/h | 1,07 s in aria, poi un altro salto di 0,25 s | meno di 0,75 s, un salto solo, ferma sulle molle entro 0,7 s |
| Gradino di 35 cm, da 10 a 80 km/h | si ferma come contro un muro | lo sale, e le resta più dell'80% della velocità |
| 100–0 km/h | 33,5 m | fra 26,5 e 30 m |
| Freno e gas insieme | niente | gira sul posto per più di un giro in 4 s, l'asse davanti si sposta di meno di 30 cm |
| Frenate diritte da 60 km/h nelle strade vere (circa 1.300) | al peggio 0,050 rad di deviazione | al peggio 0,031 |

Le curve intere, per rifare i grafici:
`cargo test --release -p game-domain -- --ignored --nocapture the_curves`.

## Le fonti

Descrizioni pubbliche fatte da chi gioca e da chi modifica, lette il 1/1/2027:

- [Handling Tools, guida](https://eddlm.github.io/Handling-Tools/guide): presa al picco e in scivolata, freni per ruota, resistenza dell'aria, centro del peso
- [Understanding and editing handling](https://github-wiki-see.page/m/5mods/tutorials/wiki/Handling-%E2%80%90-Understanding-and-editing-GTAV's-Handling): smorzamento in compressione e in estensione, limiti della corsa, barre, perdita di presa a bassa velocità
- [Discussione sulla sgommata](https://steamcommunity.com/app/271590/discussions/0/611704730330465115) e [sul controllo in volo](https://steamcommunity.com/app/271590/discussions/0/611704730320760254)
- [Comandi](https://www.bisecthosting.com/blog/gta-v-controls-guide-pc-playstation-xbox-keyboard-mouse-gamepad): levetta destra premuta per guardare dietro
- [Driving](https://gta.wiki/w/Driving): lo stesso pedale frena e fa retromarcia, la camera che guarda dietro

Per il secondo giro, lette il 2/1/2027:

- [Che cosa fa ogni valore](https://gtacars.net/gta5/glossary) e [come si avvicinano alle prestazioni vere](https://github-wiki-see.page/m/5mods/tutorials/wiki/Guide-for-achieving-close-realism-results-in-performance-for-car-handlings): spinta piatta che cala a fine giri, freni divisi per asse, presa in g, barre
- [RAV4 del 2000](https://www.auto-data.net/en/toyota-rav4-ii-xa20-5-door-2.0i-16v-150hp-4wd-3846): potenza, peso, aerodinamica
- Forester 2.5 XT: [prova americana](https://acurazine.com/forums/car-talk-5/subaru-forester-2-5-xt-runs-13-8-%4097-bone-stock-108063), [prova tedesca](https://de.motor1.com/reviews/170774/subaru-forester-25xt-210-ps-starker-express-suv/), [scheda](https://zeperfs.com/en/fiche9654-subaru-forester-2-5-xt.htm)
- [Stabilità statica misurata dalla NHTSA](https://crashstats.nhtsa.dot.gov/Api/Public/ViewPublication/809868): RAV4 1,22, media dei SUV 1,17, delle auto 1,41
- [Momenti d'inerzia di auto vere](https://www.me.psu.edu/sommer/me481/notes_07_04.pdf) (Heydinger, 1999)
- [ABS su asfalto](https://nhtsa.gov/sites/nhtsa.gov/files/absperformancefinalreport.pdf) (NHTSA): attrito che sale quando si rallenta, tempi del piede

Per la camera, lette il 2/1/2027:

- [Custom Camera V Plus](https://www.gta5-mods.com/sl/scripts/custom-camera-v-plus), che descrive quella di serie: libera piano, decisa in velocità
- Discussioni di chi gioca: [il ritorno dopo un momento](https://steamcommunity.com/app/271590/discussions/0/611703999972682423/?ctp=4), [chi si trova la camera girata](https://steamcommunity.com/app/271590/discussions/0/359543542236923956)
