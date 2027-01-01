import type { ReactNode } from "react"
import { Slider } from "@/components/ui/slider"
import { Switch } from "@/components/ui/switch"
import type { Engine } from "@/game/engine"
import type { Quality, Settings } from "@/game/settings"
import { cn } from "@/lib/utils"

const QUALITIES: { quality: Quality; name: string }[] = [
  { quality: "bassa", name: "Bassa" },
  { quality: "media", name: "Media" },
  { quality: "alta", name: "Alta" },
]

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
        <div className="flex gap-1 rounded-lg bg-muted p-1" role="radiogroup" aria-label="Grafica">
          {QUALITIES.map(({ quality, name }) => (
            <button
              key={quality}
              type="button"
              role="radio"
              aria-checked={quality === settings.quality}
              onClick={() => reload(quality)}
              className={cn(
                "flex-1 rounded-md px-3 py-1 text-sm outline-none focus-visible:ring-[3px] focus-visible:ring-ring/50",
                quality === settings.quality ? "bg-background font-medium" : "text-muted-foreground",
              )}
            >
              {name}
            </button>
          ))}
        </div>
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
