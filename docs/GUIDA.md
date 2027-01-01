# Come si guida, e perché

L'autore vuole una guida «come GTA»: pronta, con un peso che si sente, facile
finché si guida piano e spettacolare quando si esagera. Qui c'è che cosa
abbiamo ripreso, con quali numeri, e da dove viene la descrizione. Il modello,
i numeri e il codice sono nostri: dalle fonti viene solo **come si comporta**.

I numeri stanno in `crates/domain/src/car.rs` e in `car/` (`springs`, `tyres`);
il corpo che cade e rotola è in `around.rs` ([ADR 0007](adr/0007-il-corpo-dell-auto.md));
la camera è in `client/src/chase.rs`.

## Che cosa si è ripreso

| Comportamento | Da noi |
|---|---|
| Le molle frenano in modo **diverso** quando entrano e quando escono: chi atterra affonda e non rimbalza | `GOES_IN` 11, `COMES_OUT` 24 (critico: 26); in fondo c'è un fermo che restituisce poco |
| La corsa delle molle ha un limite sopra e uno sotto, e una barra lega le due ruote dello stesso asse | `TRAVEL`, `STOP`, `BAR` |
| La presa ha un **picco** a pochi gradi e cala quando si scivola | `STIFF`, `SHAPE`: picco a 8°, poi tre quarti |
| Accelerando da fermi in curva la coda si allarga un poco | `LOOSE`, fino a 58 km/h |
| La spinta è divisa fra gli assi, e la velocità massima è dove la spinta pareggia l'aria | `IN_FRONT` 40%, `POWER`, `DRAG`: 210 km/h |
| I freni si dividono per il peso che c'è sugli assi | `BRAKES` 1,36 volte il peso |
| Il freno a mano prende solo le ruote dietro, che perdono la presa di lato | `LOCKED` |
| Lo sterzo gira meno quanto più si va forte, e nelle sbandate controsterza da solo | `ROUND`, `INTO_SLIDE` |
| **Freno e gas insieme**: le ruote davanti ferme, quelle dietro girano a vuoto e fumano; con lo sterzo il muso fa da perno | `BURNS_*`, `PIVOTS` 2,9 rad/s, `HELD` |
| Lo stesso pedale frena e poi fa retromarcia; lasciando il gas il motore trattiene | `feet`, `HOLDING` |
| In volo le mani fanno ancora qualcosa | `FLIES`: muso con la levetta avanti e indietro (Maiusc e Ctrl), fianchi con lo sterzo |
| Il corpo beccheggia e si inclina quanto basta a sentire il peso, non a ribaltarsi in curva | `DIPS`, `LEANS`, e il peso basso (`WEIGHT_AT`) |
| Tenendo premuta la levetta destra si guarda dietro, e lasciandola si torna avanti, di colpo | `Eyes::behind`, anche con X |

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

L'auto è un corpo solo, libero in ogni direzione: può salire su un fianco,
rotolare giù per una scarpata, strisciare sul tetto. Le curve normali non la
ribaltano; una rampa presa con le ruote di un lato solo sì. Se resta a ruote
in su si può dondolarla con sterzo e pedali; dopo tre secondi ferma torna sulle
ruote lì vicino. R (o B) la rimette in strada subito.

## La camera

Segue dove va l'auto, non come gira su sé stessa. La levetta e il mouse dicono
**dove** guardare e gli occhi ci arrivano con morbidezza (`Aside`), uguale a 30
o a 144 fotogrammi; dopo un momento, e solo se l'auto si muove, tornano da soli
sulla strada.

## Prima e dopo

«Prima» è misurato sul codice di prima; «adesso» è il limite che le prove di
`car/tests.rs` controllano a ogni giro, su Linux e su Windows:

| | Prima | Adesso |
|---|---|---|
| Rampa di un metro e mezzo a 80 km/h | 1,07 s in aria, poi un altro salto di 0,25 s | meno di 0,75 s, un salto solo, ferma sulle molle entro 0,7 s |
| Gradino di 35 cm, da 10 a 80 km/h | si ferma come contro un muro | lo sale, e le resta più dell'80% della velocità |
| 100–0 km/h | 33,5 m | fra 26,5 e 30 m |
| Freno e gas insieme | niente | gira sul posto per più di un giro in 4 s, l'asse davanti si sposta di meno di 30 cm |
| Frenate diritte da 60 km/h nelle strade vere (1.317) | al peggio 0,053 rad di deviazione | al peggio 0,050 |

## Le fonti

Descrizioni pubbliche fatte da chi gioca e da chi modifica, lette il 1/1/2027:

- [Handling Tools, guida](https://eddlm.github.io/Handling-Tools/guide): presa al picco e in scivolata, freni per ruota, resistenza dell'aria, centro del peso
- [Understanding and editing handling](https://github-wiki-see.page/m/5mods/tutorials/wiki/Handling-%E2%80%90-Understanding-and-editing-GTAV's-Handling): smorzamento in compressione e in estensione, limiti della corsa, barre, perdita di presa a bassa velocità
- [Discussione sulla sgommata](https://steamcommunity.com/app/271590/discussions/0/611704730330465115) e [sul controllo in volo](https://steamcommunity.com/app/271590/discussions/0/611704730320760254)
- [Comandi](https://www.bisecthosting.com/blog/gta-v-controls-guide-pc-playstation-xbox-keyboard-mouse-gamepad): levetta destra premuta per guardare dietro
- [Driving](https://gta.wiki/w/Driving): lo stesso pedale frena e fa retromarcia, la camera che guarda dietro
