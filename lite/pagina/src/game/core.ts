// The rules of the game, compiled from Rust (crates/browser), and the words they speak. What is here is only the shape
// of what goes in and out: the same names are in crates/browser/src/shown.rs and commands.rs.

import start, { Ariminum } from "@/nucleo/game_browser"
import wasm from "@/nucleo/game_browser_bg.wasm?url"

export type Triple = [number, number, number]
export type Mode = "poligono" | "guida"

export interface Ride {
  at: Triple
  /** quaternion, x y z w */
  turn: [number, number, number, number]
  yaw: number
  steer: number
  /** for each wheel: how far it has turned, how much higher than at rest it is */
  wheels: [number, number][]
  speed: number
  /** 0 is reverse */
  gear: number
  /** the tyres that slide or spin so much that one sees it; `dust` is earth, and not burnt rubber */
  smoke: { wheel: number; much: number; dust: boolean }[]
  /** the brakes let go and take again */
  pulsing: boolean
  braking: boolean
  /** it lies on a side or on its roof */
  over: boolean
  driven: number
}

/** From where a car is seen: the rules say it (crates/app/src/chase.rs). */
export interface Sight {
  at: Triple
  ahead: Triple
  up: Triple
  /** how many times as wide as usual */
  wide: number
}

export interface Targets {
  phase: "practice" | "countdown" | "running" | "over"
  left: number
  points: number
  downed: number
  accuracy: number | null
  /** foot (x, y, z), yaw, how far up */
  targets: [number, number, number, number, number][]
}

export type Happened =
  | { what: "step" | "landed"; on: string }
  | { what: "shot"; from: Triple; to: Triple | null; normal: Triple | null; on: string | null }
  | { what: "empty" | "reload" | "taken" | "splash" | "back" | "upright" }
  | { what: "target"; head: boolean; down: boolean }
  | { what: "started"; running: boolean }
  | { what: "ended"; points: number }
  | { what: "bump"; speed: number; wall: boolean }

export interface Shown {
  now: number
  eyes: { at: Triple; yaw: number; pitch: number; aim: number }
  me: { speed: number; stride: number; sprinting: boolean; flying: boolean }
  hand: { gun: string; rounds: number; magazine: number; reloading: number | null; spread: number } | null
  car: Ride | null
  sight: Sight | null
  range: Targets | null
  place: string | null
  happened: Happened[]
}

/** The commands are a row of so many numbers: what each is, crates/browser/src/commands.rs says. */
export const NUMBERS = 12
/** What is held, as bits of number 10 of the commands. */
export const HELD = { sprint: 1, jump: 2, crouch: 4, trigger: 8, sights: 16, handBrake: 32, behind: 64 } as const
/** What was pressed, as bits of number 11. */
export const PRESSED = { jump: 1, fly: 2, trigger: 4, reload: 8, start: 16, back: 32, swap: 64, view: 128 } as const

/** How the tyres hold in a bend. */
export type Tyres = "generosa" | "vera"

let memory: WebAssembly.Memory | null = null

/** Downloads and prepares the program; quick, and only once. */
export const loadProgram = async () => {
  memory = (await start({ module_or_path: wasm })).memory
}

/** How many bytes the rules hold: most of them are the triangles of the city. */
export const heldByTheRules = () => memory?.buffer.byteLength ?? 0

export class Core {
  private readonly game: Ariminum

  constructor(walk: Uint8Array, places: Uint8Array) {
    this.game = new Ariminum(walk, places)
  }

  /** A zone, by its place in the index. */
  addZone(zone: number, file: Uint8Array) {
    return this.game.addZone(zone, file)
  }

  /** It is far by now: nobody shoots there. */
  dropZone(zone: number) {
    this.game.dropZone(zone)
  }

  begin(mode: Mode, place: string, seed: number) {
    this.game.begin(mode, place, seed)
  }

  leave() {
    this.game.leave()
  }

  advance(seconds: number, commands: Float32Array): Shown | null {
    const told = this.game.advance(seconds, commands)
    return told ? (JSON.parse(told) as Shown) : null
  }

  fit(tyres: Tyres) {
    this.game.fit(tyres)
  }
}
