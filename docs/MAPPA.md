# La mappa: come si prende

Il gioco legge il **pacchetto** della mappa, formato **1**. Il contratto è in
`docs/PACCHETTO.md`, `docs/CAMMINABILITA.md` e `docs/MATERIALI.md` della repo
pubblica `fmichael98/Rimini3D`, ramo `main` (fino al 31/12/2026 la mappa stava in
`fmichael98/rimini`, ramo `insieme`).

**Ultima mappa provata: commit `857032a` di `Rimini3D`, 31/12/2026.**
Lo stesso commit è in `mappa-commit.txt`, che legge il flusso di Windows.

## Farsi il pacchetto

Dalla cartella della repo `Rimini3D`, senza cambiare niente lì dentro:

```sh
scripts/pacchetto_mappa.sh /una/cartella/fuori      # oppure --leggera /una/cartella
```

Se la toolchain fissata non si scarica: `rustup override set stable` in quella
cartella. La prima volta dura qualche minuto. Il risultato, `rimini-mappa/`,
pesa circa 390 MB: **non entra in questa repo** (è in `.gitignore`). Va messo
nella radice della repo, accanto al programma, o indicato con `--map`.

## Dentro lo zip del gioco

La mappa può viaggiare nello stesso zip del gioco: il flusso `Windows` la
prende da una *release* di questa repo, `mappa-<commit>`, dove il pacchetto è
allegato (fuori da git) insieme alla sua impronta. Se quella release non c'è,
lo zip esce senza mappa e chi gioca la mette accanto. Le sessioni cloud non
possono creare release: la fa l'autore, così:

```sh
gh release create mappa-<commit> rimini-mappa.zip rimini-mappa.zip.sha256 \
    --prerelease --title "Mappa <commit>" --notes "Pacchetto della mappa, ingresso della build."
```

e si scrive il commit in `mappa-commit.txt`.

## Quale mappa si sta guardando

Nel menu, in pausa e con F3 c'è scritto `Mappa: ramo · commit · data` e
`Gioco: ramo · commit · data`. La mappa li prende da `pacchetto.json` (`ramo` è più
giovane del formato: se manca si scrive il resto). Il gioco li prende da
`ARIMINUM_RAMO`, `ARIMINUM_COMMIT` e `ARIMINUM_DATA` quando si compila: li mettono i
flussi di GitHub. A casa si possono non mettere.

## Gli oggetti, uno per uno

Dalla mappa del 2/1/2027 il pacchetto può avere `oggetti.glb` e `oggetti.json`
(`docs/PACCHETTO.md` della mappa, ADR 0033 di quella repo). Se ci sono tutti e
due, le mesh di `citta.glb` con `extras.oggetti` si saltano e gli oggetti si
muovono ([`OGGETTI.md`](OGGETTI.md)); se ne manca uno, tutto resta com'era.
Un tipo che non si conosce ancora si disegna e si comporta secondo la sua posa;
un modello in un file che non si conosce si lascia fuori.

## Regole

- La repo della mappa è in **sola lettura**: niente commit, push o flussi.
- La mappa cambia più volte al giorno. Nel codice **nessuna coordinata scritta
  a mano**: i posti si prendono per nome da `luoghi.json`.
- I campi sconosciuti si ignorano; una materia nuova è `Matter::Other`, una
  superficie nuova si disegna com'è, con un tono che cambia piano. Un **formato** diverso da 1 si rifiuta.
- Un difetto della mappa non si aggira e non si corregge: si scrive in
  `SEGNALAZIONI-MAPPA.md` con est, nord e commit.

## Quando si passa a una mappa più nuova

1. `GAME_MAP=/…/rimini-mappa cargo test --release -p game-map -- --ignored --nocapture`:
   legge la città intera, dice materie sconosciute, bersagli, luoghi dove non
   si può stare.
2. Schermate di controllo (`docs/STRUMENTI.md`).
3. Si allega il pacchetto a una release (sopra) e si aggiorna il commit, qui e in `mappa-commit.txt`.
