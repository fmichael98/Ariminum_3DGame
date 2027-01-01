# Ariminum lite: il gioco nel browser

Una pagina servita dal server di casa. Le regole sono quelle del gioco
(`game-domain`, `game-app`) compilate in WebAssembly; il disegno è di three.js.
Perché così: [ADR 0008](adr/0008-ariminum-nel-browser.md).

```
pacchetto leggero della mappa ──cuoci──► zone, lontananze, indice ─┐
game-domain + game-app ──wasm32──► game-browser ─┐                 │
lite/pagina (TypeScript, three.js, React) ───────┴──► web/ ◄───────┘
crates/server ──► ariminum (un programma solo) ──► zip per SMonitor
```

## Le cartelle

| Dove | Che cosa |
|---|---|
| `crates/browser` | la porta fra le regole e la pagina: `commands`, `play`, `shown` |
| `crates/lite` | il formato delle zone e il programma `cuoci` |
| `crates/server` | il server `ariminum` |
| `lite/pagina` | la pagina: `src/game` disegna, `src/screens` è React |
| `lite/impacco` | ciò che va nello zip: `install.sh`, servizio, `smonitor.toml` |
| `lite/prova` | la prova col browser vero |

## Farla

Il modo normale è il flusso `Ariminum lite` di GitHub (Actions → Run workflow):
controlla, cuoce, impacchetta, **installa lo zip come SMonitor** e apre la
pagina con un browser. Registri e schermate vanno nel ramo `lite-prove`, lo
zip negli artefatti del giro e, a pezzi da 45 MB, nel ramo `lite-prove-zip`:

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
del nome dello zip, e quella che SMonitor confronta.

## Installarla

SMonitor → **Nuova app** → lo zip → porta e password. Dettagli e file in
`lite/impacco/LEGGIMI.txt`. Aggiornare = caricare lo zip nuovo: la
configurazione resta. La password non è in nessun file: il server tiene la sua
impronta (Argon2).

## Quando cambia il gioco

- **Le regole** (fisica, armi, bersagli): si rifà lo zip. La pagina non si tocca.
- **Come si legge una cosa dal nucleo** (`car::Pose`, `range::Phase`…): cambia
  solo `crates/browser/src/shown.rs`, e il compilatore dice dove.
- **Un comando nuovo**: un numero in `commands.rs` e in `controls.ts`.
- **La mappa**: `mappa-commit.txt`, e si rifà lo zip.

## Guardarla e misurarla

Nella pagina, «Mostra fotogrammi e memoria». Con `?prova` nell'indirizzo la
pagina mette `window.ariminum` a disposizione di chi la prova: `report` dice
tutto ciò che si vede. Senza scheda video i fotogrammi non dicono niente;
triangoli, pezzi, byte e millesimi della pagina sì.
