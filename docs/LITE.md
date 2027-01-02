# Ariminum lite: il gioco nel browser

Una pagina servita dal server di casa. Le regole sono quelle del gioco
(`game-domain`, `game-app`) compilate in WebAssembly; il disegno è di three.js.
Perché così: [ADR 0010](adr/0010-ariminum-nel-browser.md).

```
pacchetto leggero della mappa ──cuoci──► zone, lontananze, indice ─┐
game-domain + game-app ──wasm32──► game-browser ─┐                 │
lite/pagina (TypeScript, three.js, React) ───────┴──► web/ ◄───────┘
crates/server ──► ariminum (il server) + cuoci ──► zip per SMonitor
```

## Le cartelle

| Dove | Che cosa |
|---|---|
| `crates/browser` | la porta fra le regole e la pagina: `commands`, `play`, `shown` |
| `crates/lite` | il formato delle zone e il programma `cuoci` |
| `crates/server-core` | le regole del server: utenti, sessioni, quale mappa vale |
| `crates/server` | il server `ariminum`: rotte, file, preparazione delle mappe |
| `lite/pagina` | la pagina: `src/game` disegna, `src/screens` è React, `src/admin` è il pannello |
| `lite/impacco` | ciò che va nello zip: `install.sh`, servizio, `smonitor.toml` |
| `lite/windows.sh` | lo zip del gioco per Windows da scaricare, col suo `versione.json` |
| `lite/prova` | la prova col browser vero; `finta_larga.py` fa una Rimini larga per misurare |

## Farla

Il modo normale è il flusso `Ariminum lite` di GitHub (Actions → Run workflow):
controlla, cuoce, impacchetta, **installa lo zip come SMonitor** e apre la
pagina con un browser. Prende anche il gioco per Windows dall'ultimo giro buono
del flusso «Windows» (il ramo è `RAMO_WINDOWS` in `lite.yml`). Registri e
schermate vanno nel ramo scritto in `ESITI` (`lite-prove-03`), lo zip negli
artefatti del giro e, a pezzi da 45 MB, nel ramo `…-zip`:

```sh
cat ariminum.zip.* > ariminum.zip && sha256sum ariminum.zip   # SHA256SUMS
```

Su un computer collegato, con Rust, Node 22 e `zip`:

```sh
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version <quella in Cargo.lock> --locked
lite/pacchetto.sh /una/rimini-mappa-leggera dist     # docs/MAPPA.md, variante --leggera
```

Una versione nuova: si alza `version` in `crates/server/Cargo.toml`. È quella
del nome dello zip, e quella che SMonitor confronta. SMonitor accetta 200 MB:
`pacchetto.sh` si ferma a 180. Se non ci si sta, si toglie il gioco per Windows,
che si può caricare dal pannello.

## Installarla

SMonitor → **Nuova app** → lo zip → porta e password. È la password di **admin**.
Dettagli e file in `lite/impacco/LEGGIMI.txt`. Aggiornare = caricare lo zip nuovo:
configurazione, utenti e mappe caricate restano. Dalla 0.1.0, che aveva una password
sola: si entra come `admin` con quella.

**Da GitHub**: il config dice a SMonitor da quale repository aggiornarsi
(`github_repo`); lo legge alla prima installazione. Chi ha già il config senza
quella riga lo scrive una volta in SMonitor (servizio → configurazione →
Repository). Attenzione: SMonitor prende **l'ultimo rilascio che ha uno zip**,
qualunque zip. In questa repo anche il gioco per Windows (`v*`) e la mappa
(`mappa-*`) si pubblicano come zip: dopo uno di quelli proporrebbe il file
sbagliato (l'installazione si rifiuterebbe, senza danni). Per usarlo davvero i
rilasci della versione per browser vanno in una repo loro, o gli altri in un
altro formato.

## Il pannello

Dal menu del gioco, **Pannello** (o `/admin`); lo vede solo chi amministra.

- **Utenti**: nuovo utente (la prima password la inventa il server e si vede una
  volta sola; al primo accesso se ne sceglie una), nuova password, sospendi, togli.
- **Mappa**: quale si usa (commit, giorno), e una nuova in quattro mosse:
  1. in Rimini3D: Actions → `Pacchetto mappa` → Run workflow;
  2. si scarica l'artefatto `rimini-mappa` (o si fa `scripts/pacchetto_mappa.sh`);
  3. si trascina quello zip nel pannello, così com'è;
  4. il server la controlla e la prepara; quando è pronta la usa.
  «Rimetti quella di prima» torna indietro. Chi sta giocando non si accorge di niente.
- **Windows**: il gioco per Windows che si scarica; se ne può caricare uno più nuovo
  (l'artefatto `Ariminum-windows` del flusso «Windows», così com'è). Vale il più recente.
- **Sistema**: versione, spazio, comandi da SSH.

I dati sono in `/var/lib/ariminum`: `utenti.json` (solo impronte), `mappe.json` e una
cartella per mappa in `mappe/`, con dentro anche `originale.zip`. In `windows/` il gioco
caricato dal pannello.

## Scaricare il gioco per Windows e la mappa

Dal menu, **Scarica per Windows**: due zip, per chi ha fatto l'accesso.

- **Il gioco** arriva dentro lo zip dell'app. `versione.json`, accanto ad `Ariminum.exe`,
  dice versione, commit, data e quale formato di mappa legge; senza, valgono la data del
  programma e il formato 1.
- **La mappa** è il pacchetto originale di quella in uso, come l'ha mandato chi amministra
  (quello interno, se era nello zip di GitHub). Quella arrivata con l'app e quelle caricate
  con la 0.2.0 non ce l'hanno: vanno caricate di nuovo, e la pagina lo dice. Va via con la
  sua mappa.
- Se il gioco legge un altro formato, la pagina avvisa.
- I file vanno a flusso, con ripresa (`Range`, `If-Range`), al massimo otto insieme, ognuno
  in un filo suo; se qualcuno sta scaricando una zona, aspettano lui. Dietro Caddy non
  serve niente: gli zip non li comprime e non li trattiene.

## Come si parte in fretta

Il menu compare appena si legge `citta.json`. Mentre si sceglie arrivano il nucleo, i
dati per camminare e le zone intorno al luogo scelto, le più vicine per prime; con la
guida, l'auto. «Gioca» aspetta solo 50–60 metri intorno (90 per i bersagli); il resto
viene mentre si gioca. Le regole lasciano andare le zone oltre 700 metri, e gli alberi si
piantano uno per uno solo vicino: così regge anche una mappa larga.

## Quando cambia il gioco

- **Le regole** (fisica, armi, bersagli): si rifà lo zip. La pagina non si tocca.
- **Come si legge una cosa dal nucleo** (`car::Pose`, `range::Phase`…): cambia
  solo `crates/browser/src/shown.rs`, e il compilatore dice dove.
- **La camera dell'auto** è quella del nucleo (`crates/app/src/chase.rs`): la pagina
  mette la sua dove dice (`sight`), e non ha numeri suoi. La guida: [`GUIDA.md`](GUIDA.md).
- **Un comando nuovo**: un numero in `commands.rs` e in `controls.ts`.
- **La mappa**: si carica dal pannello. Quella dello zip è il commit di
  `mappa-commit.txt`.
- **Il formato delle zone** (`crates/lite/src/zone.rs`, `index.rs`): si alza
  `index::VERSION`, e `FORMAT` in `engine.ts`; le mappe caricate vanno ricaricate.

## Guardarla e misurarla

Nella pagina, «Mostra fotogrammi e memoria». Con `?prova` nell'indirizzo la
pagina mette `window.ariminum` a disposizione di chi la prova: `report` dice
tutto ciò che si vede. Senza scheda video i fotogrammi non dicono niente;
triangoli, pezzi, byte e millesimi della pagina sì.
