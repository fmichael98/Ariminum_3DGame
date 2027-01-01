// The heartbeat of the page: downloads what is needed, lets the time of the game pass, draws. Outside React, that only
// reads `state` and calls what is public here.

import { CarModel } from "@/game/car"
import { City, type Index, type Spot } from "@/game/city"
import { Controls, type Wish } from "@/game/controls"
import { Core, heldByTheRules, loadProgram, type Mode, type Shown } from "@/game/core"
import { Eyes } from "@/game/eyes"
import { Outside, Progress, readFile, readSheet } from "@/game/files"
import { RangeView } from "@/game/range"
import { Stage } from "@/game/scene"
import { DETAIL, keepSettings, readSettings, type Settings } from "@/game/settings"

/** What is played, as the menu says it. */
export type Play = "esplora" | "bersagli" | "guida"
const MODES: Record<Play, Mode> = { esplora: "poligono", bersagli: "poligono", guida: "guida" }

export type Phase =
  | { at: "loading"; part: number }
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
  /** seconds from the opening of the page to the first frame one could play in */
  ready: number | null
}

/** Before the game begins there is city this far around, in metres. */
const AROUND = { guida: 130, esplora: 60, bersagli: 90 } as const
const FORMAT = 1

export class Engine {
  state: State = {
    phase: { at: "loading", part: 0 },
    play: "esplora",
    settings: readSettings(),
    index: null,
    shown: null,
    said: null,
    map: false,
    mouse: false,
    measures: null,
    ready: null,
  }

  private readonly readers = new Set<() => void>()
  /** who draws at every frame: the small map */
  readonly frames = new Set<(shown: Shown) => void>()
  private core: Core | null = null
  private city: City | null = null
  private stage: Stage | null = null
  private eyes: Eyes | null = null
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

  /** Everything that is needed wherever one goes. */
  async open() {
    try {
      const progress = new Progress((part) => this.set({ phase: { at: "loading", part } }))
      const index = await readSheet<Index>("citta.json")
      if (index.version !== FORMAT) throw new Error("la pagina e la città non sono della stessa versione: ricarica la pagina")
      progress.expect(index.walk.bytes + index.places.bytes)
      const [walk, places, car] = await Promise.all([
        readFile(index.walk, progress),
        readFile(index.places, progress),
        CarModel.load(),
        loadProgram(),
      ])
      const detail = DETAIL[this.state.settings.quality]
      this.core = new Core(walk, places)
      this.stage = new Stage(this.canvas, index.sun, detail)
      const sharp = Math.min(detail.sharp, this.stage.renderer.capabilities.getMaxAnisotropy())
      this.city = new City(index, this.core, detail.reach, sharp)
      this.eyes = new Eyes(this.core)
      this.car = car
      this.stage.scene.add(this.city.group, car.group, this.range.group)
      this.set({ index, phase: { at: "menu" } })
      requestAnimationFrame((now) => this.frame(now))
    } catch (problem) {
      this.fail(problem)
    }
  }

  /** Where one is proposed to begin. */
  spots(play: Play): Spot[] {
    const has = { esplora: "range", bersagli: "range", guida: "street" } as const
    return (this.state.index?.spots ?? []).filter((spot) => spot[has[play]])
  }

  /** Call it from a click: the browser gives the mouse only then. */
  async play(play: Play, spot: Spot) {
    const { city, core, eyes } = this
    if (!city || !core || !eyes) return
    this.controls.hold()
    try {
      const progress = new Progress((part) => this.set({ phase: { at: "arriving", part } }))
      this.set({ play, phase: { at: "arriving", part: 0 }, shown: null, said: null })
      await city.prepare(spot.from[0], -spot.from[1], AROUND[play], progress)
      core.begin(MODES[play], spot.name, Math.floor(Math.random() * 1e9))
      const first = core.advance(0, new Float32Array(8))
      if (first) {
        const [x, , z] = first.car?.at ?? first.eyes.at
        await city.prepare(x, z, 30, progress)
      }
      this.range.clear()
      eyes.settle()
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

  private more = false

  private addTheRest() {
    const { city } = this
    if (this.more || !city) return
    this.more = true
    const { crowns, trees } = city.index
    city.addTheRest(Promise.all([readFile(crowns), readFile(trees)])).then(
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
    this.set({ phase: { at: "menu" }, shown: null, map: false })
  }

  choose(some: Partial<Settings>) {
    const settings = { ...this.state.settings, ...some }
    keepSettings(settings)
    this.set({ settings })
  }

  private wished(wish: Wish) {
    if (wish === "view") this.eyes?.next()
    if (wish === "map") this.set({ map: !this.state.map })
    if (wish === "pause") this.pause()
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
    if (!core || !city || !stage || !eyes) return
    const { at } = state.phase
    if (at !== "playing" && at !== "paused") return
    this.seconds += seconds
    const aim = state.shown?.eyes.aim ?? 0
    const { row, turn, look } = this.controls.take(seconds, aim)
    const shown = core.advance(at === "playing" ? seconds : 0, at === "playing" ? row : new Float32Array(8))
    if (!shown) return
    if (at === "playing" && shown.car) eyes.look(turn, look, seconds)
    eyes.place(stage.camera, shown, state.settings.view, seconds)
    this.car?.show(shown.car)
    this.range.show(state.play === "bersagli" ? shown.range : null)
    this.range.happened(shown.happened)
    this.range.fade(seconds)
    this.words(shown)
    if (now - this.followed > 90) {
      this.followed = now
      const before = city.state.here
      city.follow(stage.camera.position.x, stage.camera.position.z)
      if (city.state.here !== before) stage.shadeAgain()
    }
    stage.render()
    for (const draw of this.frames) draw(shown)
    if (at === "playing") stage.keepUp(seconds)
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
      if (event.what === "started") this.say(event.running ? "Via!" : "Pronti…")
      if (event.what === "ended") this.say(`Tempo scaduto: ${event.points} punti`)
      if (event.what === "target" && event.down) this.say(event.head ? "Alla testa!" : "A terra")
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
