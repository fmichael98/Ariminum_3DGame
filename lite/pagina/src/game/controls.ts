// Keyboard, mouse and game pad: from the hands to the row of numbers the rules read (crates/browser/src/commands.rs).

import { HELD, NUMBERS, PRESSED } from "@/game/core"

/** Radians for a pixel of the mouse, on foot and around a car. */
const ON_FOOT = 0.0019
const AROUND = 0.0026
/** A stick at rest is never quite in the middle; the one that steers is trusted a little more. */
const REST = 0.22
const STEER_REST = 0.12
const STEER_WHOLE = 0.92

const clamp = (value: number) => Math.min(1, Math.max(-1, value))

const steady = (x: number, y: number) => {
  const far = Math.hypot(x, y)
  const part = far < REST ? 0 : Math.min(1, (far - REST) / (1 - REST)) / far
  return { x: x * part, y: y * part }
}

const fine = (pushed: number) => {
  const far = (Math.abs(pushed) - STEER_REST) / (STEER_WHOLE - STEER_REST)
  return Math.sign(pushed) * Math.min(1, Math.max(0, far)) ** 1.15
}

/** What the page itself is asked, and the rules are not. */
export type Wish = "map" | "pause"

/** Buttons of a pad in the order of the standard: A B X Y, shoulders, triggers, back and start, sticks, cross. */
export const PAD = {
  a: 0, b: 1, x: 2, y: 3, rb: 5, lt: 6, rt: 7, view: 8, start: 9, leftStick: 10, rightStick: 11,
  up: 12, down: 13, left: 14, right: 15,
}

/** The pads there are, as the page knows them. */
export const padsHere = () =>
  (navigator.getGamepads?.() ?? []).filter((pad): pad is Gamepad => !!pad?.connected && pad.mapping === "standard")

const PRESSES: Record<string, number> = {
  Space: PRESSED.jump,
  KeyV: PRESSED.fly,
  KeyE: PRESSED.start,
  KeyT: PRESSED.back,
  KeyQ: PRESSED.swap,
  KeyC: PRESSED.view,
}

export class Controls {
  private readonly keys = new Set<string>()
  private readonly buttons = new Set<number>()
  private pressed = 0
  private turned = { x: 0, y: 0 }
  private pads = new Set<number>()
  private readonly off = new AbortController()
  private readonly row = new Float32Array(NUMBERS)
  /** the mouse moves the eyes only while the game holds it */
  held = false
  driving = false
  enabled = false

  constructor(
    private readonly canvas: HTMLCanvasElement,
    private readonly wish: (wish: Wish) => void,
    private readonly speed: () => number,
  ) {
    const { signal } = this.off
    window.addEventListener("keydown", (event) => this.down(event), { signal })
    window.addEventListener("keyup", (event) => this.keys.delete(event.code), { signal })
    window.addEventListener("blur", () => this.release(), { signal })
    canvas.addEventListener("mousedown", (event) => {
      if (!this.enabled) return
      if (!this.held) return this.hold()
      this.buttons.add(event.button)
      if (event.button === 0) this.pressed |= PRESSED.trigger
    }, { signal })
    window.addEventListener("mouseup", (event) => this.buttons.delete(event.button), { signal })
    canvas.addEventListener("contextmenu", (event) => event.preventDefault(), { signal })
    window.addEventListener("mousemove", (event) => {
      if (!this.held || !this.enabled) return
      const radians = (this.driving ? AROUND : ON_FOOT) * this.speed()
      this.turned.x -= event.movementX * radians
      this.turned.y -= event.movementY * radians
    }, { signal })
    document.addEventListener("pointerlockchange", () => {
      const held = document.pointerLockElement === canvas
      const lost = this.held && !held
      this.held = held
      // Esc gives the mouse back: whoever pressed it wants to stop
      if (lost && this.enabled) this.wish("pause")
    }, { signal })
  }

  /** Takes the mouse: only after a click or a key, or the browser refuses. */
  hold() {
    try {
      // some browsers answer with a promise, some with nothing
      void Promise.resolve(this.canvas.requestPointerLock() as unknown).catch(() => undefined)
    } catch {
      // without it one plays with the keys
    }
  }

  free() {
    this.release()
    if (document.pointerLockElement) document.exitPointerLock()
  }

  private release() {
    this.keys.clear()
    this.buttons.clear()
    this.pressed = 0
    this.turned = { x: 0, y: 0 }
  }

  private down(event: KeyboardEvent) {
    const shortcut = event.metaKey || event.altKey || (event.ctrlKey && !event.code.startsWith("Control"))
    if (!this.enabled || shortcut) return
    if (event.code.startsWith("Arrow") || event.code === "Space" || event.code === "Tab") event.preventDefault()
    if (event.repeat) return
    this.keys.add(event.code)
    if (event.code === "KeyM") this.wish("map")
    else if (event.code === "Escape" || event.code === "KeyP") this.wish("pause")
    else if (event.code === "KeyR") this.pressed |= this.driving ? PRESSED.back : PRESSED.reload
    else this.pressed |= PRESSES[event.code] ?? 0
  }

  private push(more: string[], less: string[]) {
    const one = (keys: string[]) => (keys.some((key) => this.keys.has(key)) ? 1 : 0)
    return one(more) - one(less)
  }

  /** The row for the rules. What was pressed is taken. */
  take(seconds: number, aim: number) {
    const pad = this.pad()
    const turn = this.turned
    this.turned = { x: 0, y: 0 }
    const one = (...keys: string[]) => this.push(keys, [])
    const [gas, brake] = [one("KeyW", "ArrowUp"), one("KeyS", "ArrowDown")]
    const ahead = gas - brake
    const aside = this.push(["KeyD", "ArrowRight"], ["KeyA", "ArrowLeft"])
    const slower = 1 - 0.38 * aim
    const has = (key: string) => this.keys.has(key)
    const held =
      (has("ShiftLeft") || pad.sprint ? HELD.sprint : 0) |
      (has("Space") || pad.jump ? HELD.jump : 0) |
      // Ctrl with W closes the window in some browsers: X as well
      (has("ControlLeft") || has("KeyX") || pad.crouch ? HELD.crouch : 0) |
      (this.buttons.has(0) || pad.trigger ? HELD.trigger : 0) |
      (this.buttons.has(2) || pad.sights ? HELD.sights : 0) |
      (has("Space") || pad.handBrake ? HELD.handBrake : 0) |
      (this.driving && (has("KeyX") || pad.behind) ? HELD.behind : 0)
    this.row[0] = clamp(ahead - pad.left.y)
    this.row[1] = clamp(aside + pad.left.x)
    this.row[2] = clamp(aside + pad.steer)
    // both at once is not nothing: the front wheels are held and the rear ones spin
    this.row[3] = clamp(gas + pad.gas)
    this.row[4] = clamp(brake + pad.brake)
    // Ctrl with W closes the window in some browsers: Z as well
    this.row[5] = clamp(this.push(["ShiftLeft", "ShiftRight"], ["ControlLeft", "ControlRight", "KeyZ"]) - pad.left.y)
    if (this.driving) {
      this.row[6] = turn.x
      this.row[7] = turn.y
      this.row[8] = pad.look.x
      this.row[9] = -pad.look.y
    } else {
      this.row[6] = turn.x * slower - pad.look.x * 2.8 * slower * seconds
      this.row[7] = turn.y * slower - pad.look.y * 1.9 * slower * seconds
      this.row[8] = this.row[9] = 0
    }
    this.row[10] = held
    this.row[11] = this.pressed | pad.pressed
    this.pressed = 0
    return this.row
  }

  private pad() {
    const now = new Set<number>()
    const asked = {
      left: { x: 0, y: 0 }, look: { x: 0, y: 0 }, steer: 0, gas: 0, brake: 0, pressed: 0,
      sprint: false, jump: false, crouch: false, trigger: false, sights: false, handBrake: false, behind: false,
    }
    for (const pad of padsHere()) {
      const value = (button: number) => pad.buttons[button]?.value ?? 0
      pad.buttons.forEach((button, index) => button.pressed && now.add(index))
      asked.left = steady(pad.axes[0] ?? 0, pad.axes[1] ?? 0)
      asked.look = steady(pad.axes[2] ?? 0, pad.axes[3] ?? 0)
      asked.steer += fine(pad.axes[0] ?? 0) + value(PAD.right) - value(PAD.left)
      asked.gas += value(PAD.rt)
      asked.brake += value(PAD.lt)
      asked.trigger ||= value(PAD.rt) > 0.4
      asked.sights ||= value(PAD.lt) > 0.4
    }
    asked.jump = now.has(PAD.a)
    asked.handBrake = now.has(PAD.a) || now.has(PAD.rb)
    asked.behind = now.has(PAD.rightStick)
    asked.crouch = now.has(PAD.b)
    asked.sprint = now.has(PAD.leftStick)
    const fresh = (button: number) => now.has(button) && !this.pads.has(button)
    if (this.enabled) {
      if (fresh(PAD.start)) this.wish("pause")
      if (fresh(PAD.view)) this.wish("map")
      if (fresh(PAD.y)) asked.pressed |= PRESSED.view
      if (fresh(PAD.a)) asked.pressed |= PRESSED.jump
      if (fresh(PAD.rt)) asked.pressed |= PRESSED.trigger
      if (fresh(PAD.x)) asked.pressed |= PRESSED.reload
      if (fresh(PAD.up)) asked.pressed |= PRESSED.fly
      if (fresh(PAD.rb)) asked.pressed |= PRESSED.swap
      if (fresh(PAD.down)) asked.pressed |= PRESSED.start
      if (this.driving && fresh(PAD.b)) asked.pressed |= PRESSED.back
    }
    this.pads = now
    return asked
  }

  /** The hands on a pad feel something: how strong, up to 1, and for how long. */
  shake(strong: number, weak: number, milliseconds: number) {
    for (const pad of padsHere()) {
      const effect = { duration: milliseconds, strongMagnitude: Math.min(1, strong), weakMagnitude: Math.min(1, weak) }
      // not every browser can, and nobody minds
      void pad.vibrationActuator?.playEffect?.("dual-rumble", effect)?.catch(() => undefined)
    }
  }

  dispose() {
    this.off.abort()
  }
}
