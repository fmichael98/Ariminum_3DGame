# Il piano di lavoro

Che cosa stiamo costruendo, a che punto siamo, chi fa che cosa e come non
pestarsi i piedi. Vale per tutti: persone e modelli.

- **Lo stato di ogni lavoro** sta nelle [issue](https://github.com/fmichael98/Ariminum_3DGame/issues), non qui.
- **Come si contribuisce**, passo per passo: [`CONTRIBUTING.md`](../CONTRIBUTING.md).
- **Le regole del codice**: [`CLAUDE.md`](../CLAUDE.md).
- **Che cosa è già fatto**: [`ROADMAP.md`](ROADMAP.md).

## L'obiettivo

**Ariminum**: più modi di giocare dentro la mappa 3D del centro storico di
Rimini, su PC. Deve essere, in quest'ordine:

1. **Fluido.** Prima i fotogrammi, poi la bellezza. Niente scatti, niente scie.
2. **Giusto sotto le mani.** Correre, sparare e guidare devono rispondere subito
   e fare quello che ci si aspetta.
3. **Bello.** Luci, armi, auto e suoni credibili, di notte e di giorno.
4. **Vario.** La stessa città per modi diversi: scontri, guida, gare, zombie,
   guardie e ladri.
5. **Insieme.** In rete, con gli amici.

**La mappa la fa un'altra repo**, [Rimini3D](https://github.com/fmichael98/Rimini3D):
qui la si legge e basta (`docs/MAPPA.md`).

## Le tappe

Ognuna è una *milestone* di GitHub.

| Tappa | Che cosa vuol dire finita |
|---|---|
| **1. Fluido e pulito** | 60 fotogrammi fissi in Alta sul PC dell'autore, nessuno scatto oltre 25 ms, nessuno sfarfallio, impostazioni che bastano a chiunque |
| **2. In auto** | si guida volentieri con il controller; gare con percorso, giri e avversari |
| **3. Lo scontro** | armi varie, avversari credibili, obiettivi: una partita da rifare |
| **4. In rete** | due amici giocano insieme; poi dodici |
| **5. Altri modi** | zombie a ondate, guardie e ladri, ciò che verrà |
| **6. La città che risponde** | panchine, lampioni, vasi e vetri che si spostano, si piegano, si rompono ([`OGGETTI.md`](OGGETTI.md)). Restano le vetrine dei negozi |

Le tappe 1, 2 e 3 procedono insieme e toccano parti diverse: è lì che un
collaboratore nuovo parte più in fretta. La 4 comincia quando le regole della 3
non cambiano più ogni giorno.

## Chi fa che cosa

| | |
|---|---|
| **L'autore** | decide che cosa entra, prova sul suo PC, guarda le schermate, ascolta i suoni |
| **Il coordinatore** | tiene in ordine le issue, guarda le pull request, unisce, prepara le versioni |
| **Chi collabora** | persone e modelli: le issue `libera` |

Le sessioni cloud non hanno scheda video, audio né controller: ciò che va
provato su un PC vero porta l'etichetta `da provare sul PC`.

## Le aree, e di chi sono i file

Chi prende una issue di un'area è il solo a toccarne i file finché non ha
finito. Due issue di aree diverse vanno avanti insieme senza parlarsi.

| Area | Regole | Ciò che si vede |
|---|---|---|
| `movimento` | `domain`: `body`, `walkable`, `world` | `client`: `scene`, `input`, `spyglass` |
| `armi` | `weapon`, `range`, `target` | `gun`, `models`, `impact`, `targets`; `assets/armi`, `scripts/armi.py` |
| `avversari` | `mind`, `nav`, `skirmish`, `fighter` | `people`; `scripts/personaggio.py` |
| `guida` | `car`, `drive`, `streets` | `car`, `chase`, `dash`, `engine`, `pad`; `assets/veicoli`, `scripts/auto.py` |
| `grafica` | — | `city`, `night`, `canvas`, `costs`, `loading`; `assets/shaders` |
| `interfaccia` | `app`: `settings`, `chart`, `atlas`, `signs`, `view` | `menu`, `naming`, `worldmap`, `marks`, `hud`, `board`, `minimap`, `look`, `text` |
| `oggetti` | `things`, `around/loose`, `around/solids/things` | `street`; `crates/map`: `things`, `panes` |
| `suono` | — | `sound`; `assets/suoni` |
| `rete` | `app`: `session`, porte nuove | un crate nuovo |
| `mappa` | `crates/map` | `SEGNALAZIONI-MAPPA.md` |

### I file che toccano tutti

| File | Come |
|---|---|
| `client/src/text.rs` | solo le proprie righe, vicino a quelle dello stesso argomento |
| `client/src/lib.rs`, `app/src/session.rs`, `app/src/settings.rs` | la propria riga; un cambio di forma si annuncia nella issue |
| `domain/src/fixtures.rs` | si aggiunge, non si sposta ciò che c'è: altre prove ci contano |
| `*.glb`, `*.wav` | **non si uniscono**: uno alla volta. Si rifanno con lo script, non a mano |
| `Cargo.lock` | in uno scontro si tiene quello di `main` e si ricompila |
| ADR | il numero si prenota nella issue |

## Le etichette

| Stato (una sola) | |
|---|---|
| `libera` | nessuno ci lavora |
| `presa` | qualcuno ci lavora: non cominciarla, chiedi |
| `in coda` | assegnata, comincia dopo |
| `bloccata` | aspetta una decisione, la mappa o un'altra issue |

Area: quelle della tabella sopra. Grandezza: `piccola` (ore), `media` (un
giorno o due), `grande` (da dividere). In più: `difetto`, `da provare sul PC`.

## Le regole per non scontrarsi

1. **Una issue, una persona, un ramo, una pull request.** Senza issue non si
   comincia: se manca, si apre.
2. **Si prende prima di cominciare**, dicendo quali file si toccano. Vale chi
   scrive per primo. Dopo **tre giorni senza un commit** torna `libera`.
3. **Pezzi piccoli e finiti.** Meglio tre pull request da un giorno che una da
   una settimana.
4. **Chi cambia un tipo condiviso** (`domain`, `app`) lo dice nella issue e
   aggiorna subito chi lo usa.
5. **Le regole prima, la vista dopo**: una modalità nuova entra come modulo del
   dominio con le sue prove, poi si disegna. Sono due pull request.

## Come arriva su `main`

```text
issue presa → ramo → pull request in bozza (subito) → CI verde → schermate
→ sguardo dell'autore se cambia l'aspetto → un commit solo su main → issue chiusa
```

- `main` è sempre verde e sempre giocabile. Se si rompe, ripararlo viene prima
  di tutto.
- **Aggiorna il tuo ramo da `main` spesso**, e sempre prima di chiedere lo sguardo.
- Unisce il coordinatore. Chi apre una pull request non se la unisce da sé.
- Una versione da provare: flusso `Windows` su `main`, più il pacchetto della
  mappa del commit scritto in `mappa-commit.txt`. **Gioco e mappa vanno cambiati
  insieme**: un gioco vecchio disegna male una mappa nuova.

## Da dove cominciare

1. Leggi `CLAUDE.md`, poi `ARCHITECTURE.md` (un quarto d'ora).
2. Fai girare `cargo xtask check --core`: non serve la mappa.
3. Prendi una issue `libera` e `piccola`:
   [eccole](https://github.com/fmichael98/Ariminum_3DGame/issues?q=is%3Aopen+label%3Alibera+label%3Apiccola).
