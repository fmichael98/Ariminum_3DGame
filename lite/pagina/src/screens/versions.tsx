import type { Index } from "@/game/city"
import { GAME, version } from "@/lib/made"
import { cn } from "@/lib/utils"

/** Branch, commit and day of the map and of the game: small, always there. */
export function Versions({ index, className }: { index: Index | null; className?: string }) {
  return (
    <div data-versions className={cn("text-xs text-muted-foreground", className)}>
      {index && <div>{version("Mappa", [index.branch, index.commit, index.date])}</div>}
      <div>{GAME}</div>
    </div>
  )
}
