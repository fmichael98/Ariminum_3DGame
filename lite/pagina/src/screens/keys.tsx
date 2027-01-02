import type { Play } from "@/game/engine"

const COMMON: [string, string][] = [["M", "mappa grande"], ["Esc", "pausa"]]

const ON_FOOT: [string, string][] = [
  ["W A S D", "cammina"],
  ["Mouse", "guarda"],
  ["Maiusc", "corri"],
  ["Spazio", "salta, tenuto balza"],
  ["X o Ctrl", "abbassati, di corsa scivola"],
  ["V", "vola, e di nuovo a terra"],
]

const KEYS: Record<Play, [string, string][]> = {
  esplora: [...ON_FOOT, ...COMMON],
  bersagli: [
    ...ON_FOOT,
    ["Tasto sinistro", "spara"],
    ["Tasto destro", "mira"],
    ["R", "ricarica"],
    ["Q", "cambia arma"],
    ["E", "comincia o smetti la prova"],
    ["T", "torna al posto di tiro"],
    ...COMMON,
  ],
  guida: [
    ["W · RT", "gas"],
    ["S · LT", "freno, retromarcia"],
    ["W + S · RT + LT", "sgommata; con lo sterzo gira sul posto"],
    ["A D · levetta", "sterza"],
    ["Spazio · A, RB", "freno a mano"],
    ["Maiusc, Z · levetta", "in volo: muso giù, su"],
    ["Mouse · levetta destra", "guardati intorno"],
    ["X · R3", "guarda dietro, finché lo tieni"],
    ["C · Y", "cambia visuale"],
    ["R · B", "rimetti l'auto in strada"],
    ["M · View", "mappa grande"],
    ["Esc · Menu", "pausa"],
  ],
}

export function Keys({ play }: { play: Play }) {
  return (
    <dl className="grid grid-cols-[auto_1fr] gap-x-4 gap-y-1.5 text-sm sm:grid-cols-[auto_1fr_auto_1fr]">
      {KEYS[play].map(([key, does]) => (
        <div key={key} className="contents">
          <dt className="font-medium whitespace-nowrap">{key}</dt>
          <dd className="text-muted-foreground">{does}</dd>
        </div>
      ))}
    </dl>
  )
}
