// The heartbeat of the page: downloads what is needed, lets the time of the game pass, draws. Outside React, that only
// reads `state` and calls what is public here.

import { CarModel } from "@/game/car"
import { City, type Index, type Spot } from "@/game/city"
import { Controls, type Wish } from "@/game/controls"
import { Core, heldByTheRules, loadProgram, type Mode, NUMBERS, type Shown } from "@/game/core"
import { Eyes } from "@/game/eyes"
import { Outside, Progress, readFile, readSheet } from "@/game/files"
import { PadInPages } from "@/game/pad-in-pages"
import { RangeView } from "@/game/range"
import { Stage } from "@/game/scene"
import { DETAIL, keepSettings, readSettings, type Settings } from "@/game/settings"
import { Smoke } from "@/game/smoke"

/** What is played, as the menu says it. */
export type Play = "esplora" | "bersagli" | "guida"
const MODES: Record<Play, Mode> = { esplora: "poligono", bersagli: "poligono", guida: "guida" }

export type Phase =
  | { at: "loading" }
  | { at: "menu" }
  | { at: "arriving"; part: number }
  | { at: "playing" }
  | { at: "paused" }
  | { at: "failed"; words: string }

export interface Measures {
  frames: number
  worst: number
  /** milliseconds of a frame spent by the page itself: rules, drawing orders; the card not counted */
  work: number
  calls: number
  triangles: number
  pixels: number
  /** megabytes: of the page (only some browsers tell) and of the rules */
  page: number | null
  rules: number
}

export interface State {
  phase: Phase
  play: Play
  settings: Settings
  index: Index | null
  /** a few times a second: for what is written over the city */
  shown: Shown | null
  /** the last thing worth a word */
  said: string | null
  map: boolean
  /** the game holds the mouse */
  mouse: boolean
  measures: Measures | null
  /** seconds from the opening of the page to the menu, and to the first frame one could play in */
  menu: number | null
  ready: number | null
}

/** Before the game begins there is city this far around, in metres; the rest comes while one plays, the nearest first. */
const AROUND = { guida: 60, esplora: 50, bersagli: 90 } as const
const FORMAT = 1
/** In the menu, after the place one is about to begin from, this long before all the rest, in milliseconds. */
const IDLE = 1500
/** How long, at most, one waits for pictures and shaders once the city is there, in milliseconds. */
const WARM = 2500

export class Engine {
  state: State = {
    phase: { at: "loading" },
    play: "esplora",
    settings: readSettings(),
    index: null,
    shown: null,
    said: null,
    map: false,
    mouse: false,
    measures: null,
    menu: null,
    ready: null,
  }

  private readonly readers = new Set<() => void>()
  /** who draws at every frame: the small map */
  readonly frames = new Set<(shown: Shown) => void>()
  private core: Core | null = null
  private city: City | null = null
  private stage: Stage | null = null
  private readonly eyes = new Eyes()
  private readonly smoke = new Smoke()
  /** everything one needs to play, wherever one goes: it is made ready behind the menu */
  private ready: Promise<void> = new Promise(() => undefined)
  private coming: ((part: number) => void) | null = null
  private car: CarModel | null = null
  private readonly range = new RangeView()
  private readonly controls: Controls
  private last = 0
  private told = 0
  private followed = 0
  private quiet = 0
  private times: number[] = []
  private worked = 0
  private seconds = 0

  constructor(private readonly canvas: HTMLCanvasElement) {
    this.controls = new Controls(canvas, (wish) => this.wished(wish), () => this.state.settings.mouse)
    new PadInPages((button) => this.padInPages(button))
    window.addEventListener("resize", () => this.stage?.fit())
    canvas.addEventListener("webglcontextlost", (event) => {
      event.preventDefault()
      this.fail("La scheda video si è persa per strada: ricarica la pagina.")
    })
  }

  readonly subscribe = (reader: () => void) => {
    this.readers.add(reader)
    return () => void this.readers.delete(reader)
  }

  readonly read = () => this.state

  private set(some: Partial<State>) {
    this.state = { ...this.state, ...some }
    for (const reader of this.readers) reader()
  }

  private fail(problem: unknown) {
    if (problem instanceof Outside) return location.assign("/accesso")
    console.error(problem)
    this.controls.enabled = false
    this.controls.free()
    this.set({ phase: { at: "failed", words: problem instanceof Error ? problem.message : String(problem) } })
  }

  /** The menu as soon as one knows which map it is; the rest while one chooses. */
  async open() {
    try {
      const index = await readSheet<Index>("citta.json")
      if (index.version !== FORMAT) throw new Error("la pagina e la città non sono della stessa versione: ricarica la pagina")
      this.ready = this.prepare(index)
      // a failure is told by whoever plays, or at once if nobody does yet
      this.ready.catch((problem: unknown) => this.fail(problem))
      this.set({ index, phase: { at: "menu" }, menu: performance.now() / 1000 })
    } catch (problem) {
      this.fail(problem)
    }
  }

  /** Everything that is needed wherever one goes. */
  private async prepare(index: Index) {
    const progress = new Progress((part) => this.coming?.(part))
    progress.expect(index.walk.bytes + index.places.bytes)
    const [walk, places] = await Promise.all([
      readFile(index.walk, progress),
      readFile(index.places, progress),
      loadProgram(),
    ])
    const { quality, tyres } = this.state.settings
    const detail = DETAIL[quality]
    this.core = new Core(walk, places)
    this.core.fit(tyres)
    this.stage = new Stage(this.canvas, index.sun, detail)
    const sharp = Math.min(detail.sharp, this.stage.renderer.capabilities.getMaxAnisotropy())
    this.city = new City(index, this.core, detail.reach, sharp, quality === "bassa")
    this.stage.scene.add(this.city.group, this.range.group, this.smoke.points)
    requestAnimationFrame((now) => this.frame(now))
  }

  private carComing: Promise<void> | null = null

  /** Only who drives needs it at once. */
  private readonly bringTheCar = () => {
    this.carComing ??= CarModel.load().then((car) => {
      this.car = car
      this.stage?.scene.add(car.group)
    })
    return this.carComing
  }

  /** Where one is proposed to begin. */
  spots(play: Play): Spot[] {
    const has = { esplora: "range", bersagli: "range", guida: "street" } as const
    return (this.state.index?.spots ?? []).filter((spot) => spot[has[play]])
  }

  /** In the menu one is about to choose this: what is there comes already. */
  async propose(play: Play, spot: Spot) {
    try {
      await this.ready
      if (this.state.phase.at !== "menu") return
      const zones = this.city?.prepare(spot.from[0], -spot.from[1], AROUND[play])
      await Promise.all([zones, play === "guida" ? this.bringTheCar() : null])
      // who presses «Gioca» at once does not wait behind what is not needed yet
      await new Promise((later) => setTimeout(later, IDLE))
      if (this.state.phase.at === "menu") this.addTheRest()
    } catch {
      // who plays there asks again, and is told
    }
  }

  /** Call it from a click: the browser gives the mouse only then. */
  async play(play: Play, spot: Spot) {
    this.controls.hold()
    try {
      const say = (part: number) => this.set({ phase: { at: "arriving", part } })
      this.set({ play, phase: { at: "arriving", part: 0 }, shown: null, said: null })
      // the two waits are one bar: what is needed anywhere, and what is needed here
      this.coming = (part) => say(part * 0.3)
      const car = this.ready.then(play === "guida" ? this.bringTheCar : undefined)
      await this.ready
      this.coming = null
      const { city, core } = this
      if (!city || !core) return
      const progress = new Progress((part) => say(0.3 + part * 0.7))
      await city.prepare(spot.from[0], -spot.from[1], AROUND[play], progress)
      const seed = Math.floor(Math.random() * 1e9)
      let first: Shown | null = null
      // a car begins in a street near by, chosen by what is there: if more of the city comes, it is chosen again
      for (let tries = 0; tries < 3; tries++) {
        core.begin(MODES[play], spot.name, seed)
        first = core.advance(0, new Float32Array(NUMBERS))
        const [x, , z] = first?.car?.at ?? first?.eyes.at ?? [spot.from[0], 0, -spot.from[1]]
        if (!(await city.prepare(x, z, AROUND[play], progress))) break
      }
      await car
      await this.warm()
      this.range.clear()
      this.smoke.clear()
      this.eyes.settle()
      this.stage?.shadeAgain()
      this.controls.driving = play === "guida"
      this.controls.enabled = true
      this.last = 0
      const ready = this.state.ready ?? performance.now() / 1000
      this.set({ phase: { at: "playing" }, shown: first, ready })
      this.addTheRest()
    } catch (problem) {
      this.fail(problem)
    }
  }

  /** The pictures of what is near, and then the shaders that use them; but nobody waits long for it. */
  private async warm() {
    const until = performance.now() + WARM
    while ((this.city?.state.pictures ?? 0) > 0 && performance.now() < until) await new Promise((later) => setTimeout(later, 50))
    const late = new Promise<void>((later) => setTimeout(later, Math.max(0, until - performance.now())))
    await Promise.race([this.stage?.warm(), late])
  }

  private more = false

  private addTheRest() {
    const { city } = this
    if (this.more || !city) return
    this.more = true
    const rest = city.addTheRest().then(this.bringTheCar)
    rest.then(
      () => this.stage?.shadeAgain(),
      // the city near is there all the same: one plays, and says it
      (problem: unknown) => this.say(problem instanceof Error ? problem.message : String(problem)),
    )
  }

  pause() {
    if (this.state.phase.at !== "playing") return
    this.controls.enabled = false
    this.controls.free()
    this.set({ phase: { at: "paused" } })
  }

  resume() {
    if (this.state.phase.at !== "paused") return
    this.controls.hold()
    this.controls.enabled = true
    this.last = 0
    this.set({ phase: { at: "playing" } })
  }

  leave() {
    this.core?.leave()
    this.controls.enabled = false
    this.controls.free()
    this.range.clear()
    this.car?.show(null)
    this.smoke.clear()
    this.set({ phase: { at: "menu" }, shown: null, map: false })
  }

  choose(some: Partial<Settings>) {
    const settings = { ...this.state.settings, ...some }
    keepSettings(settings)
    if (some.tyres) this.core?.fit(some.tyres)
    this.set({ settings })
  }

  private wished(wish: Wish) {
    if (wish === "map") this.set({ map: !this.state.map })
    if (wish === "pause") this.pause()
  }

  /** A pad in the pages: B goes back to the game from a pause, as Start does. */
  private padInPages(button: "back" | "start") {
    const open = document.querySelector("[role=dialog], [role=listbox]") !== null
    const resumes = this.state.phase.at === "paused" && (button === "start" || !open)
    if (resumes) this.resume()
    return resumes
  }

  private say(said: string) {
    this.quiet = 2.6
    this.set({ said })
  }

  private frame(now: number) {
    requestAnimationFrame((next) => this.frame(next))
    const seconds = this.last ? Math.min(0.25, (now - this.last) / 1000) : 1 / 60
    this.last = now
    const from = performance.now()
    try {
      this.step(seconds, now)
      this.worked += performance.now() - from
    } catch (problem) {
      if (this.state.phase.at !== "failed") this.fail(problem)
    }
  }

  private step(seconds: number, now: number) {
    const { core, city, stage, eyes, state } = this
    if (!core || !city || !stage) return
    const { at } = state.phase
    if (at !== "playing" && at !== "paused") return
    this.seconds += seconds
    const aim = state.shown?.eyes.aim ?? 0
    const row = this.controls.take(seconds, aim)
    const plays = at === "playing"
    const shown = core.advance(plays ? seconds : 0, plays ? row : new Float32Array(NUMBERS))
    if (!shown) return
    eyes.place(stage.camera, shown, state.settings.view, seconds)
    this.car?.show(shown.car)
    this.range.show(state.play === "bersagli" ? shown.range : null)
    this.range.happened(shown.happened)
    this.range.fade(seconds)
    if (this.car) this.smoke.drift(shown.car, this.car.tyre, stage.high, plays ? seconds : 0)
    this.words(shown)
    this.feel(shown, now)
    if (now - this.followed > 90) {
      this.followed = now
      const before = city.state
      city.follow(stage.camera.position.x, stage.camera.position.z)
      const after = city.state
      if (after.here !== before.here || after.trees !== before.trees) stage.shadeAgain()
    }
    stage.render()
    for (const draw of this.frames) draw(shown)
    if (plays) stage.keepUp(seconds)
    this.measure(seconds)
    if (now - this.told > 100) {
      this.told = now
      if (this.quiet > 0) this.quiet -= 0.1
      this.set({ shown, mouse: this.controls.held, said: this.quiet > 0 ? this.state.said : null })
    }
  }

  private words(shown: Shown) {
    for (const event of shown.happened) {
      if (event.what === "splash") this.say("In acqua! Si torna in strada.")
      if (event.what === "upright") this.say("Di nuovo sulle ruote")
      if (event.what === "started") this.say(event.running ? "Via!" : "Pronti…")
      if (event.what === "ended") this.say(`Tempo scaduto: ${event.points} punti`)
      if (event.what === "target" && event.down) this.say(event.head ? "Alla testa!" : "A terra")
    }
  }

  private pulsed = 0

  /** The hands feel what the car hits, and the brakes that let go and take again: the same as the other edition. */
  private feel(shown: Shown, now: number) {
    for (const event of shown.happened) {
      if (event.what === "bump") {
        const strong = event.speed / (event.wall ? 12 : 9)
        this.controls.shake(strong, strong * 0.6, event.wall ? 260 : 140)
      }
      if (event.what === "splash") this.controls.shake(0.6, 0.36, 400)
    }
    if (shown.car?.pulsing && now - this.pulsed > 110) {
      this.pulsed = now
      this.controls.shake(0, 0.3, 50)
    }
  }

  private measure(seconds: number) {
    this.times.push(seconds)
    const whole = this.times.reduce((sum, one) => sum + one, 0)
    if (whole < 1) return
    const memory = (performance as { memory?: { usedJSHeapSize: number } }).memory
    const info = this.stage?.renderer.info.render
    this.set({
      measures: {
        frames: this.times.length / whole,
        worst: Math.max(...this.times) * 1000,
        work: this.worked / this.times.length,
        calls: info?.calls ?? 0,
        triangles: info?.triangles ?? 0,
        pixels: this.stage?.pixels ?? 100,
        page: memory ? memory.usedJSHeapSize / 1e6 : null,
        rules: heldByTheRules() / 1e6,
      },
    })
    this.times = []
    this.worked = 0
  }

  /** For the trial with a real browser (lite/prova): what a person would read from the screen. */
  get report() {
    return { ...this.state, index: undefined, city: this.city?.state, seconds: this.seconds }
  }
}
