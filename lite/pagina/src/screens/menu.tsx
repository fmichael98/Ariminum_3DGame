import { CarIcon, CrosshairIcon, FootprintsIcon, type LucideIcon } from "lucide-react"
import { useEffect, useState } from "react"
import { Button } from "@/components/ui/button"
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@/components/ui/select"
import type { Engine, Play, State } from "@/game/engine"
import { api, type Me } from "@/lib/api"
import { cn } from "@/lib/utils"
import { Credits } from "@/screens/credits"
import { Downloads } from "@/screens/downloads"
import { Preferences } from "@/screens/preferences"
import { Versions } from "@/screens/versions"

const PLAYS: { play: Play; name: string; words: string; icon: LucideIcon }[] = [
  { play: "esplora", name: "Esplora", words: "A piedi per le strade, o in volo sopra i tetti.", icon: FootprintsIcon },
  { play: "guida", name: "Guida libera", words: "Un'auto e tutto il centro storico. Anche col controller.", icon: CarIcon },
  { play: "bersagli", name: "Bersagli", words: "Un minuto contro le sagome: conta la mira.", icon: CrosshairIcon },
]

const FIRST = "Piazza Tre Martiri"

export function Menu({ engine, state }: { engine: Engine; state: State }) {
  const [play, setPlay] = useState<Play>(state.play)
  const spots = engine.spots(play)
  const [name, setName] = useState(FIRST)
  const [me, setMe] = useState<Me | null>(null)
  useEffect(() => {
    // without it one plays all the same
    api<Me>("/api/me").then(setMe, () => undefined)
  }, [])
  const spot = spots.find((one) => one.name === name) ?? spots.find((one) => one.name === FIRST) ?? spots[0]
  // what is chosen is made ready while one is still choosing
  const chosen = spot?.name
  useEffect(() => {
    if (spot) void engine.propose(play, spot)
    // a spot is the same as long as its name is
  }, [engine, play, chosen])
  return (
    <main data-page className="pointer-events-auto h-full overflow-y-auto bg-background">
      <div className="mx-auto flex min-h-full w-full max-w-4xl flex-col justify-center gap-8 px-6 py-10">
        <header>
          <h1 className="text-5xl font-semibold tracking-tight">Ariminum</h1>
          <p className="mt-2 text-muted-foreground">Il centro storico di Rimini, nel browser.</p>
        </header>

        <section className="grid gap-3 sm:grid-cols-3" role="radiogroup" aria-label="Che cosa si gioca">
          {PLAYS.map(({ play: one, name, words, icon: Icon }) => (
            <button
              key={one}
              type="button"
              role="radio"
              aria-checked={one === play}
              onClick={() => setPlay(one)}
              className={cn(
                "rounded-xl border bg-card p-5 text-left transition-colors outline-none hover:bg-accent focus-visible:ring-[3px] focus-visible:ring-ring/50",
                one === play && "border-primary bg-accent",
              )}
            >
              <Icon className={cn("size-6 text-muted-foreground", one === play && "text-primary")} />
              <div className="mt-4 text-lg font-medium">{name}</div>
              <p className="mt-1 text-sm text-muted-foreground">{words}</p>
            </button>
          ))}
        </section>

        <section className="flex flex-wrap items-end gap-3">
          <div className="min-w-0 grow space-y-1.5 sm:max-w-sm">
            <label htmlFor="place" className="text-sm text-muted-foreground">
              Da dove si parte
            </label>
            <Select value={spot?.name} onValueChange={setName}>
              <SelectTrigger id="place" className="w-full">
                <SelectValue />
              </SelectTrigger>
              <SelectContent position="popper">
                {spots.map((one) => (
                  <SelectItem key={one.name} value={one.name}>
                    {one.name}
                  </SelectItem>
                ))}
              </SelectContent>
            </Select>
          </div>
          <Button autoFocus size="lg" className="px-10" disabled={!spot} onClick={() => spot && void engine.play(play, spot)}>
            Gioca
          </Button>
          <div className="sm:ml-auto">
            <Downloads admin={me?.admin ?? false} />
          </div>
        </section>

        <section className="rounded-xl border p-5">
          <Preferences engine={engine} settings={state.settings} />
        </section>

        <Versions index={state.index} />

        <footer className="flex flex-wrap items-center gap-x-4 gap-y-2 text-xs text-muted-foreground">
          <span>© OpenStreetMap contributors (ODbL)</span>
          <span>Regione Emilia-Romagna (CC BY 4.0)</span>
          <Credits index={state.index} />
          <span className="ml-auto">{me?.name}</span>
          {me?.admin && (
            <a href="/admin" className="text-primary underline-offset-4 hover:underline">
              Pannello
            </a>
          )}
          <a href="/parola" className="underline-offset-4 hover:underline">
            Cambia password
          </a>
          <form method="post" action="/uscita">
            <button type="submit" className="underline-offset-4 hover:underline">
              Esci
            </button>
          </form>
        </footer>
      </div>
    </main>
  )
}
