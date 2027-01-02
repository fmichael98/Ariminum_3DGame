import type { ReactNode } from "react"
import { Slider } from "@/components/ui/slider"
import { Switch } from "@/components/ui/switch"
import type { Tyres } from "@/game/core"
import type { Engine } from "@/game/engine"
import type { Quality, Settings } from "@/game/settings"
import { cn } from "@/lib/utils"

const QUALITIES: [Quality, string][] = [["bassa", "Bassa"], ["media", "Media"], ["alta", "Alta"]]
const HOLDS: [Tyres, string][] = [["generosa", "Generosa"], ["vera", "Vera"]]

export function Preferences({ engine, settings }: { engine: Engine; settings: Settings }) {
  const reload = (quality: Quality) => {
    if (quality === settings.quality) return
    engine.choose({ quality })
    // the renderer is made once, with its quality
    location.reload()
  }
  return (
    <div className="grid gap-x-10 gap-y-5 sm:grid-cols-2">
      <Row name="Grafica" value="">
        <Choice name="Grafica" all={QUALITIES} now={settings.quality} choose={reload} />
      </Row>
      <Row name="Tenuta in curva" value={settings.tyres === "vera" ? "come un'auto vera" : "più facile"}>
        <Choice name="Tenuta in curva" all={HOLDS} now={settings.tyres} choose={(tyres) => engine.choose({ tyres })} />
      </Row>
      <Row name="Campo visivo" value={`${settings.view}°`}>
        <Slider
          aria-label="Campo visivo"
          min={70} max={110} step={2}
          value={[settings.view]}
          onValueChange={([view]) => engine.choose({ view })}
        />
      </Row>
      <Row name="Velocità del mouse" value={settings.mouse.toFixed(1).replace(".", ",")}>
        <Slider
          aria-label="Velocità del mouse"
          min={0.2} max={4} step={0.1}
          value={[settings.mouse]}
          onValueChange={([mouse]) => engine.choose({ mouse })}
        />
      </Row>
      <div className="flex items-center justify-between gap-4 text-sm">
        <label htmlFor="numbers">Mostra fotogrammi e memoria</label>
        <Switch id="numbers" checked={settings.numbers} onCheckedChange={(numbers) => engine.choose({ numbers })} />
      </div>
    </div>
  )
}

/** A few things of which one is chosen. */
function Choice<T extends string>({ name, all, now, choose }: {
  name: string
  all: [T, string][]
  now: T
  choose: (one: T) => void
}) {
  return (
    <div className="flex gap-1 rounded-lg bg-muted p-1" role="radiogroup" aria-label={name}>
      {all.map(([one, words]) => (
        <button
          key={one}
          type="button"
          role="radio"
          aria-checked={one === now}
          onClick={() => choose(one)}
          className={cn(
            "flex-1 rounded-md px-3 py-1 text-sm outline-none focus-visible:ring-[3px] focus-visible:ring-ring/50",
            one === now ? "bg-background font-medium" : "text-muted-foreground",
          )}
        >
          {words}
        </button>
      ))}
    </div>
  )
}

function Row({ name, value, children }: { name: string; value: string; children: ReactNode }) {
  return (
    <div className="space-y-2.5 text-sm">
      <div className="flex justify-between">
        <span>{name}</span>
        <span className="text-muted-foreground">{value}</span>
      </div>
      {children}
    </div>
  )
}
