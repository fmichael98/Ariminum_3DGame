// What the player chose, kept in the browser.

import type { Reach } from "@/game/city"
import type { Tyres } from "@/game/core"

export type Quality = "bassa" | "media" | "alta"

export interface Settings {
  quality: Quality
  /** how fast the mouse turns the view; 1 is the usual */
  mouse: number
  /** how wide one sees from side to side, in degrees on a 16:9 screen */
  view: number
  /** how the tyres of the car hold in a bend */
  tyres: Tyres
  /** frames, memory: for who measures */
  numbers: boolean
}

export const USUAL: Settings = { quality: "media", mouse: 1, view: 90, tyres: "generosa", numbers: false }

export interface Detail {
  reach: Reach
  /** side of the map of the shadows, in pixels; 0: no shadows */
  shadows: number
  /** most pixels for each point of the screen */
  pixels: number
  smooth: boolean
  /** anisotropy of the pictures */
  sharp: number
}

export const DETAIL: Record<Quality, Detail> = {
  bassa: { reach: { near: 110, fine: 30, crowns: 15 }, shadows: 0, pixels: 1, smooth: false, sharp: 2 },
  media: { reach: { near: 180, fine: 60, crowns: 35 }, shadows: 2048, pixels: 1, smooth: true, sharp: 4 },
  alta: { reach: { near: 300, fine: 110, crowns: 70 }, shadows: 3072, pixels: 1.5, smooth: true, sharp: 8 },
}

const KEY = "ariminum"

const between = (value: unknown, low: number, high: number, usual: number) =>
  typeof value === "number" && Number.isFinite(value) ? Math.min(high, Math.max(low, value)) : usual

/** What is not understood is left at its usual value. */
export function readSettings(): Settings {
  let kept: Partial<Settings> = {}
  try {
    kept = JSON.parse(localStorage.getItem(KEY) ?? "{}") as Partial<Settings>
  } catch {
    // nothing kept, or nothing that can be read
  }
  return {
    quality: kept.quality && kept.quality in DETAIL ? kept.quality : USUAL.quality,
    mouse: between(kept.mouse, 0.2, 4, USUAL.mouse),
    view: between(kept.view, 70, 110, USUAL.view),
    tyres: kept.tyres === "vera" ? "vera" : USUAL.tyres,
    numbers: kept.numbers === true,
  }
}

export function keepSettings(settings: Settings) {
  try {
    localStorage.setItem(KEY, JSON.stringify(settings))
  } catch {
    // a browser that keeps nothing: they are good until the page is closed
  }
}
