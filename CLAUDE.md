# Ariminum (repo `Ariminum_3DGame`) — istruzioni per chi ci lavora

Un gioco (FPS contro avversari guidati dal computer, e guida libera in auto) dentro la mappa 3D di Rimini. Rust, nucleo
puro e deterministico, Bevy 0.20 solo come adattatore. Prima di toccare il
codice leggi `docs/ARCHITECTURE.md`; il piano, le tappe, le aree e chi fa che cosa
sono in `docs/PIANO.md`; il lavoro da fare è nelle issue di GitHub
(`docs/ROADMAP.md` è la memoria di ciò che è fatto).

## Comandi

```sh
cargo xtask check --core   # formato, lint, test, architettura: senza Bevy (un minuto)
cargo xtask check          # tutto, come la CI
cargo run --release        # il gioco (serve la mappa: docs/MAPPA.md)
```

Prima di ogni commit: `cargo fmt --all` e `cargo xtask check --core`; se hai
toccato `crates/client` o `src/`, `cargo xtask check` e **una cattura guardata
con i tuoi occhi** (`docs/STRUMENTI.md`).

## Regole che non si discutono

1. **Le dipendenze puntano verso l'interno**: `domain` ← `app` ← `map`,
   `client`. La tabella è in `xtask/src/main.rs`; aggiungerci una riga è una
   decisione da scrivere in `docs/adr/`.
2. **Niente Bevy, file, rete, orologi in `domain` e `app`.** Ciò che viene da
   fuori passa da una porta (`game-app::ports`).
3. **Stati non validi non rappresentabili**: dati grezzi → costruttore che dà
   `Result`/`Option` → tipo con campi privati. `enum` con dati, non `bool` +
   `Option`.
4. **Niente `unwrap`, `expect`, `panic!`, `todo!` fuori dai test.** Errori con
   `thiserror`, in italiano se li legge il giocatore.
5. **Determinismo**: in `domain` le funzioni trascendenti passano da `math`, il
   caso da `DetRng` con un seme, il tempo sono i passi (`Ticks`).
6. **Ogni regola ha il suo test**, accanto al codice. Un difetto: prima il test
   che lo mostra.
7. **La vista non decide**: solo `flow.rs` cambia la `Session`; il resto del
   client legge stato ed eventi. Un avversario preme tasti come una persona
   (`mind.rs`): non sposta corpi e non decide chi è colpito.
8. **Una cosa, un posto**: parole per il giocatore in `client/src/text.rs`,
   numeri delle armi in `Gun::spec`, soglie degli oggetti in `things/manners.rs`, misure del corpo in `body.rs`, colori in
   `look.rs`.
9. **La mappa non si tocca** (`docs/MAPPA.md`): sola lettura, niente coordinate
   a mano, i difetti in `SEGNALAZIONI-MAPPA.md`, il pacchetto mai nella repo.
10. **Solo cose libere o fatte da noi**, con la fonte scritta. Niente marchi,
    insegne, armi, personaggi o musiche veri o di altre opere; niente persone
    reali. I crediti della mappa restano nella pagina Crediti.
11. **Non spegnere i controlli**: niente `#[allow]` (l'unico è in
    `client/src/lib.rs`, per la forma dei sistemi Bevy);
    `#[expect(…, reason = "…")]` solo con un motivo vero.

## Come si lavora

- Una issue = un ramo = una pull request piccola (`CONTRIBUTING.md`). La issue
  si prende con un commento prima di cominciare; i file di una issue `presa` non
  si toccano. CI verde → il coordinatore unisce su `main` e controlla che anche
  lì passi; si aggiorna `docs/ROADMAP.md` con ciò che è fatto.
- **Ciò che cambia l'aspetto** (grafica, scritte, armi) si fa vedere
  all'autore con schermate **prima** di unirlo.
- Codice e commenti in **inglese**; documenti e testi di gioco in **italiano**.
  I commenti dicono il *perché*; ogni elemento pubblico ha la sua riga.
- Con l'autore: italiano, piccoli passi, niente giri di parole. Se una scelta
  non è un sì/no, proponi le risposte. I permessi si chiedono una volta sola.

## Trappole note

- **Bevy cambia a ogni versione**: non fidarti della memoria, leggi gli esempi
  in `~/.cargo/registry/src/*/bevy-0.20.1/examples/`.
- **Toolchain fissata**: dove non si scarica, `rustup override set stable`.
- **La prima compilazione di Bevy** su una macchina a due core dura un quarto
  d'ora: lanciala in sottofondo e intanto lavora sul nucleo.
- **`luoghi.json`**: il punto da cui si guarda una piazza può essere la piazza
  stessa. La direzione è `Place::yaw`, non «da qui verso il luogo».
- **L'arma è disegnata a un quarto della misura** e quattro volte più vicina
  (`gun::SMALL`), per non entrare nei muri: la bocca vera è `Muzzle`.
- **`OcclusionCulling` di Bevy 0.20.1** fa sparire a tratti ciò che si muove
  (restano buchi color cielo): è spento, `--skip-hidden` lo riaccende per
  misurare. Le posizioni compresse delle mesh non si vedono affatto.
- **Una vetrina non è un buco**: i vetri riflettono il cielo, anche quello
  sotto l'orizzonte. Prima di segnalare un difetto della mappa, guarda in giù.
- **Le condizioni di Bevy (`run_if`) si valutano tutte**, anche quando un'altra
  è già falsa: una che legge una risorsa che può mancare la prende come
  `Option<Res<…>>`, o il gioco si chiude.
- **`emissive` non passa dall'esposizione**: 1 è bianco sullo schermo, di giorno
  e di notte. La luce delle lampade invece sì: di notte i numeri sono mille
  volte più piccoli che di giorno.
- **I suoni nello spazio** sotto Bevy calano con il quadrato della distanza:
  `Voice::carried` lo compensa. Senza, a venti metri non si sente niente.
- **Niente che mescoli i fotogrammi** (ADR 0006): con l'antialiasing temporale
  chi si muove si lascia dietro una scia. È spento, e così le ombre di contatto,
  che senza si sgranano.
- **La città si dipinge su una tela** (`canvas.rs`) che può essere più piccola
  dello schermo; le scritte no. Chi aggiunge una telecamera o legge le misure
  della finestra ci pensi.
- **Due superfici alla stessa quota sfarfallano**: chi vince lo dice `rank` in
  `city.rs`, e `layers.rs` la alza di un pelo. Mai con `depth_bias`: sui
  triangoli grandi e vicini vale centimetri, e fa emergere ciò che sta sotto.
- **I suoni, senza audio, si guardano**: uno spettro e la forma dell'onda, poi un
  orecchio vero. Due motori giusti sulla carta erano un'onda quadra.
- **Un oggetto della strada non è nella città**: `world.walkable()` e
  `world.solid()` non lo vedono. Chi cammina, spara o guarda usa `World`; chi
  avanza un passo chiama poi `settle`, o niente si muove (ADR 0009).
- **Il primo oggetto sciolto cambia il mondo di Rapier** (peso, paraurti basso):
  finché non c'è, l'auto fa gli stessi conti di prima, e una prova lo vede.
- **Il prato all'orizzonte** sono triangoli di chilometri: `game-map` li
  disegna ma non li dà ai colpi.

## Fatto vuol dire

Compila, `cargo xtask check` passa, il comportamento nuovo ha un test (o una
cattura, se si vede), i documenti toccati sono aggiornati, la roadmap è
spuntata.
