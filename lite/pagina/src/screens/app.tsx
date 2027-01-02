import { useSyncExternalStore } from "react"
import { Button } from "@/components/ui/button"
import type { Engine } from "@/game/engine"
import { Dash } from "@/screens/dash"
import { Menu } from "@/screens/menu"
import { Pause } from "@/screens/pause"

/** What is on the screen over the city. */
export function App({ engine }: { engine: Engine }) {
  const state = useSyncExternalStore(engine.subscribe, engine.read)
  const { phase } = state
  switch (phase.at) {
    case "loading":
      return <Waiting words="Un momento…" part={0} />
    case "arriving":
      return <Waiting words={phase.part < 0.3 ? "Apro la città…" : "Preparo la zona di partenza…"} part={phase.part} />
    case "menu":
      return <Menu engine={engine} state={state} />
    case "playing":
      return <Dash engine={engine} state={state} />
    case "paused":
      return <Pause engine={engine} state={state} />
    case "failed":
      return (
        <div className="pointer-events-auto grid h-full place-items-center bg-background p-6">
          <div className="max-w-md space-y-4 text-center">
            <h1 className="text-xl font-semibold">Qualcosa non va</h1>
            <p className="text-muted-foreground">{phase.words}</p>
            <Button onClick={() => location.reload()}>Ricarica la pagina</Button>
          </div>
        </div>
      )
  }
}

function Waiting({ words, part }: { words: string; part: number }) {
  return (
    <div className="grid h-full place-items-center bg-background">
      <div className="w-72 space-y-4">
        <h1 className="text-3xl font-semibold tracking-tight">Ariminum</h1>
        <div
          className="h-1.5 overflow-hidden rounded-full bg-muted"
          role="progressbar"
          aria-label={words}
          aria-valuenow={Math.round(part * 100)}
        >
          <div className="h-full bg-primary transition-[width]" style={{ width: `${part * 100}%` }} />
        </div>
        <p className="text-sm text-muted-foreground">{words}</p>
      </div>
    </div>
  )
}
