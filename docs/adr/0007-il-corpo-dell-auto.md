# 0007 — Il corpo dell'auto è un corpo vero, e i contatti li risolve Rapier

**1/1/2027. Lo chiede l'autore: l'auto galleggiava, non si ribaltava, e una seconda copia della città in memoria «non
ha senso».**

## Contesto

L'auto si muoveva sulla pianta, con molle a parte per beccheggio e rollio: non poteva salire su un fianco né finire
sul tetto. Serve un corpo con sei gradi di libertà che tocchi il suolo e i muri con la sua carrozzeria.

## Che cosa si è confrontato

| | Licenza | Uguale su ogni macchina | Nel nucleo | Pesa |
|---|---|---|---|---|
| **Rapier 3D** 0.36 | Apache-2.0: va con la GPL-3.0 | sì, con `enhanced-determinism`, che esclude `simd8` | puro: niente file, orologi, motore | una ventina di crate, 23 s di compilazione |
| Avian, e i controller d'auto che ci stanno sopra | MIT o Apache-2.0 | dipende da Bevy | **no**: è Bevy | — |
| Controller di veicoli di Bullet e sue copie in Rapier | zlib, Apache-2.0 | come il motore | sì | la gomma è una sola attrito: niente picco, sgommate o freni divisi |
| Un corpo nostro | — | sì | sì | i contatti fra un guscio e dei triangoli, da scrivere e da provare |

## Decisione

1. **`rapier3d` entra in `game-domain`**, come `glam`: è calcolo puro. Lo nomina un file solo,
   `around/solids.rs`. Senza thread né `simd8`, con `enhanced-determinism`.
2. **Nessuna seconda città.** Di `Solid` e `Walkable`, che ci sono già, Rapier riceve solo i quadrati di 8 metri intorno
   all'auto (`around.rs`): il suolo disegnato come rete di triangoli, i muri della mappa come lastre. Arrivano prima
   che l'auto ci sia (fino a 0,7 secondi avanti), uno per passo, e se ne vanno quando è lontana. Quali, e in che ordine,
   lo dice solo la posizione dell'auto: mai un orologio, mai una tabella mescolata.
3. **Molle, gomme, freni e sgommate restano nostri** (`car/springs.rs`, `car/tyres.rs`): sono le regole della guida.
   Spingono il corpo; Rapier lo muove e dice che cosa ha toccato. Il suo controller di veicoli non basta: un solo
   attrito per ruota, niente picco di presa, niente perno sull'asse davanti.
4. I muri vengono dai dati della mappa e non dal disegno: una persiana o un pluviale non devono agganciare l'auto.

## Misure

Su una macchina di GitHub con quattro core:

| | Centro storico | Una finta Rimini larga (il centro tre volte, 8 × 9,6 km) |
|---|---|---|
| Triangoli della città | 5,18 milioni | 15,55 milioni |
| Triangoli dati a Rapier, al massimo | 19.351 in 23 quadrati: lo 0,4% | **gli stessi** |
| Un passo dell'auto: in media, 1 su 100, il peggiore | 0,13 · 0,27 · 0,36 ms | 0,23 · 0,36 · 0,58 ms |
| Un passo che porta un quadrato nuovo | 0,24 · 0,74 · 0,84 ms | 0,35 · 0,86 · 0,92 ms |
| Il primo passo, con i quadrati di partenza | 0,5–5,8 ms | 0,6–5,8 ms |

Prima un passo costava 0,03 ms. Un fotogramma a 60 ne dura 16,7. La mappa larga vera sta in una repo privata e qui non
è stata provata; il peso in byte delle reti di Rapier non è stato misurato, solo quanti triangoli sono.

Gli spigoli interni fra i triangoli e fra un quadrato e l'altro non si sentono: un'auto che striscia sul tetto per
quaranta metri non inciampa (`gliding_on_its_roof_it_does_not_trip_on_the_seams`), grazie a `FIX_INTERNAL_EDGES`.
A 66 m/s un muro resta un muro. Le stesse prove danno gli stessi numeri su Linux e su Windows, cifra per cifra.

## Conseguenze

- `cargo xtask check --core` compila anche Rapier.
- Dritta, l'auto sta sulle sue molle e Rapier conosce solo la carrozzeria; oltre i 55 gradi entrano anche le ruote, o
  sul fianco starebbe in bilico sul sottoporta e tornerebbe in piedi da sola come un misirizzi (è successo).
- Una copia di `Drive` ricomincia senza contatti e se li ritrova: nessuna copia porta con sé il mondo di Rapier.
- Un'altra cosa che cade o rotola (vasi, panchine: issue 28) può usare `Around` così com'è.
