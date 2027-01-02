import { Button } from "@/components/ui/button"
import type { Engine, State } from "@/game/engine"
import { Keys } from "@/screens/keys"
import { Preferences } from "@/screens/preferences"
import { Versions } from "@/screens/versions"

export function Pause({ engine, state }: { engine: Engine; state: State }) {
  return (
    <div data-page className="pointer-events-auto grid h-full place-items-center overflow-y-auto bg-black/55 p-6">
      <div className="w-full max-w-2xl space-y-6 rounded-xl border bg-card p-6 shadow-lg">
        <div className="flex flex-wrap items-center gap-3">
          <h2 className="mr-auto text-2xl font-semibold">In pausa</h2>
          <Button variant="outline" onClick={() => engine.leave()}>
            Torna al menu
          </Button>
          <Button autoFocus onClick={() => engine.resume()}>
            Continua
          </Button>
        </div>
        <Keys play={state.play} />
        <Preferences engine={engine} settings={state.settings} />
        <Versions index={state.index} />
      </div>
    </div>
  )
}
