import type { Engine, Play, State } from "@/game/engine"
import { MapView } from "@/screens/map-view"

/** The hint stays for the first ten seconds of a game, in steps. */
const BEGINNING = 600
const HINTS: Record<Play, string> = {
  esplora: "WASD cammina · Maiusc corri · Spazio salta · V vola · M mappa · Esc pausa e tutti i comandi",
  bersagli: "Tasto sinistro spara · destro mira · R ricarica · E comincia la prova · Esc pausa e tutti i comandi",
  guida: "WASD guida · W e S insieme sgommata · Spazio freno a mano · C visuale · R torna in strada · Esc tutti i comandi",
}

/** What is written over the city while one plays. */
export function Dash({ engine, state }: { engine: Engine; state: State }) {
  const { shown, play, said, settings, measures } = state
  const range = play === "bersagli" ? shown?.range : null
  return (
    <div className="relative h-full">
      {state.index && <MapView engine={engine} plan={state.index.plan} large={state.map} />}

      {shown?.place && (
        <div className="over absolute bottom-5 left-5 max-w-64 text-sm font-medium">{shown.place}</div>
      )}

      {said && (
        <div className="over absolute inset-x-0 top-1/4 text-center text-2xl font-semibold" role="status">
          {said}
        </div>
      )}

      {shown?.car?.over && !said && (
        <div className="over absolute inset-x-0 top-1/4 text-center text-lg font-medium" role="status">
          R · B: rimetti in strada, o dondola con lo sterzo
        </div>
      )}

      {shown?.car && (
        <div className="over absolute right-8 bottom-6 text-right">
          <div className="flex items-baseline justify-end gap-3">
            <span className="text-2xl font-medium text-primary">{shown.car.gear === 0 ? "R" : shown.car.gear}</span>
            <span className="text-7xl font-semibold tracking-tight">{Math.round(Math.abs(shown.car.speed) * 3.6)}</span>
            <span className="text-lg">km/h</span>
          </div>
          <div className="text-sm">{shown.car.driven.toFixed(1).replace(".", ",")} km</div>
        </div>
      )}

      {play === "bersagli" && shown?.hand && (
        <>
          <Cross spread={shown.hand.spread} />
          <div className="over absolute right-8 bottom-6 text-right">
            <div className="text-5xl font-semibold">
              {shown.hand.rounds}
              <span className="text-xl font-normal"> / {shown.hand.magazine}</span>
            </div>
            {shown.hand.reloading !== null && <div className="text-sm">ricarica…</div>}
          </div>
        </>
      )}

      {range && (
        <div className="over absolute inset-x-0 top-6 text-center">
          {range.phase === "running" && (
            <div className="text-3xl font-semibold">
              {Math.ceil(range.left)} s · {range.points} punti
            </div>
          )}
          {range.phase === "countdown" && <div className="text-5xl font-semibold">{Math.ceil(range.left)}</div>}
          {range.phase === "practice" && <div>Tiro libero. E: comincia la prova di un minuto</div>}
          {range.phase === "over" && (
            <div>
              <span className="text-3xl font-semibold">{range.points} punti</span>
              <br />
              {range.downed} sagome, {range.accuracy ?? 0}% dei colpi a segno. E: di nuovo
            </div>
          )}
        </div>
      )}

      {settings.numbers && measures && (
        <div className="over absolute top-4 left-5 space-y-0.5 text-xs">
          <div>
            {measures.frames.toFixed(0)} fotogrammi al secondo, il più lento {measures.worst.toFixed(0)} ms, della pagina {measures.work.toFixed(1)} ms
          </div>
          <div>
            {(measures.triangles / 1e6).toFixed(2)} milioni di triangoli in {measures.calls} pezzi, pixel {measures.pixels}%
          </div>
          <div>
            regole {measures.rules.toFixed(0)} MB{measures.page !== null && `, pagina ${measures.page.toFixed(0)} MB`}
          </div>
        </div>
      )}

      {shown && shown.now < BEGINNING && (
        <div className="over absolute inset-x-0 bottom-16 text-center text-sm">{HINTS[play]}</div>
      )}
      {!state.mouse && play !== "guida" && (
        <div className="over absolute inset-x-0 bottom-24 text-center text-sm font-medium">
          Fai clic sulla scena per guardarti intorno col mouse
        </div>
      )}

      <div className="over absolute inset-x-0 bottom-1.5 text-center text-[10px] opacity-80">
        © OpenStreetMap contributors · Regione Emilia-Romagna
      </div>
    </div>
  )
}

/** As wide as the cone the next shot falls in. */
function Cross({ spread }: { spread: number }) {
  const gap = Math.min(60, 4 + spread * 900)
  const arm = "absolute bg-white shadow-[0_0_2px_#000]"
  return (
    <div className="absolute top-1/2 left-1/2" aria-hidden>
      <div className={`${arm} h-0.5 w-2`} style={{ left: gap, top: -1 }} />
      <div className={`${arm} h-0.5 w-2`} style={{ right: gap, top: -1 }} />
      <div className={`${arm} h-2 w-0.5`} style={{ top: gap, left: -1 }} />
      <div className={`${arm} h-2 w-0.5`} style={{ bottom: gap, left: -1 }} />
    </div>
  )
}
