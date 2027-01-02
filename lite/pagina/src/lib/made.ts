// Which version one is looking at: of the map and of the game.

declare const __MADE__: string[]

/** What is not known is left out. */
export function version(of: string, parts: (string | undefined)[]) {
  const told = parts.filter((part) => part?.trim())
  return `${of}: ${told.length ? told.join(" · ") : "versione non scritta"}`
}

export const GAME = version("Gioco", __MADE__)
