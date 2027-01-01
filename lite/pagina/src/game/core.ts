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
  /** on the plan: east, north */
  velocity: [number, number]
  /** 0 is reverse */
  gear: number
  sliding: number
  gas: number
  braking: boolean
  driven: number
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
  | { what: "empty" | "reload" | "taken" | "splash" | "back" }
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
  range: Targets | null
  place: string | null
  happened: Happened[]
}

/** What is held, as bits of number 6 of the commands. */
export const HELD = { sprint: 1, jump: 2, crouch: 4, trigger: 8, sights: 16, handBrake: 32 } as const
/** What was pressed, as bits of number 7. */
export const PRESSED = { jump: 1, fly: 2, trigger: 4, reload: 8, start: 16, back: 32, swap: 64 } as const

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

  addZone(file: Uint8Array) {
    return this.game.addZone(file)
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

  freePart(from: Triple, to: Triple) {
    return this.game.freePart(new Float32Array(from), new Float32Array(to))
  }
}
