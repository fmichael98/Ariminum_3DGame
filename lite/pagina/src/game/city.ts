// The city that arrives a little at a time: near, its zones as they are; far, a light copy of each. The same file of a
// zone goes to the rules, that take from it what stops a shot.

import {
  Color,
  Group,
  IcosahedronGeometry,
  InstancedMesh,
  type Material,
  Matrix4,
  Mesh,
  MeshLambertMaterial,
  Quaternion,
  Vector3,
} from "three"
import type { Core } from "@/game/core"
import { type FileName, type Progress, readFile } from "@/game/files"
import { type Look, Looks } from "@/game/looks"
import { readZone, type Skin, type Zone } from "@/game/zone"

export interface ZoneSheet {
  name: string
  file: FileName
  low: [number, number, number]
  high: [number, number, number]
  triangles: number
  trees: [number, number]
}

export interface Spot {
  name: string
  at: [number, number]
  from: [number, number]
  range: boolean
  street: boolean
  arena: boolean
}

export interface Index {
  version: number
  /** the branch of the map: cities cooked before 0.4.0 do not say it */
  branch?: string
  commit: string
  date: string
  credits: string
  sun: [number, number, number]
  looks: Look[]
  zones: ZoneSheet[]
  middle: FileName
  far: FileName
  horizon: FileName
  crowns: FileName
  leaves: number | null
  trees: FileName
  walk: FileName
  places: FileName
  spots: Spot[]
  plan: { file: FileName; corner: [number, number]; metres: [number, number] }
}

/** How far things are drawn, in metres. */
export interface Reach {
  /** zones as they are */
  near: number
  /** railings, shutters, dirt */
  fine: number
  /** crowns with all their leaves */
  crowns: number
}

/** A zone that is already near goes away only this much farther: at the edge it would come and go. */
const SLACK = 50
/** Farther than this the rules let go of it too: who goes around a wide city would hold all of it. */
const FORGOTTEN = 700
/** From here on a zone is drawn as it is from afar, in metres. */
const AFAR = 450
/** From here on a crown is a ball of leaves; from there on it is not drawn. */
const BALLS = 240
const NO_CROWNS = 1600
/** Farther than this all is haze (see `scene.ts`): of a wide city one does not draw what is not seen. */
const HAZE = 3200
/** Under a zone that is near stays its coarse ground, this much lower: between two slabs one would see the sky. */
const UNDER = 0.45
/** Zones that are asked for at once; and zones whose trees are made ready in an instant. */
const AT_ONCE = 4
const TREES_AT_ONCE = 3

/** The crowns of a zone one by one: made when one comes near, for a wide city has sixty thousand. */
interface Crowns {
  near: InstancedMesh[]
  far: InstancedMesh[]
}

interface Part {
  sheet: ZoneSheet
  /** its place in the index: the rules call it so */
  number: number
  /** drawn as it is */
  near: Group | null
  fine: Mesh[]
  /** drawn from some way off: the ground, and the rest */
  ground: Mesh | null
  middle: Mesh | null
  /** drawn from afar */
  far: Mesh | null
  balls: InstancedMesh | null
  trees: Crowns | null
  /** its file is on its way */
  asked: Promise<void> | null
  /** after a failure, when it can be asked for again */
  again: number
  /** the rules have it */
  solid: boolean
  away: number
}

export class City {
  readonly group = new Group()
  private readonly looks: Looks
  private readonly parts: Part[]
  private crowns: Skin[] = []
  /** from the numbers of a crown to its metres; where every tree stands; what leaves look like */
  private own = new Matrix4()
  private table: Float32Array = new Float32Array()
  private leaves: Material | null = null
  /** zones whose file is here and waits its turn: one for each frame, not to stop the picture */
  private readonly arrived: { part: Part; file: Uint8Array }[] = []
  private broken: string | null = null

  constructor(
    readonly index: Index,
    private readonly core: Core,
    public reach: Reach,
    sharp: number,
    light: boolean,
  ) {
    this.looks = new Looks(index.looks, sharp, light)
    this.parts = index.zones.map((sheet, number) => ({
      sheet,
      number,
      near: null,
      fine: [],
      ground: null,
      middle: null,
      far: null,
      balls: null,
      trees: null,
      asked: null,
      again: 0,
      solid: false,
      away: Infinity,
    }))
  }

  /** How many zones there are, how many are near and here, pictures on their way. */
  get state() {
    const wanted = this.parts.filter((part) => part.away < this.reach.near)
    return {
      zones: this.parts.length,
      near: wanted.length,
      here: wanted.filter((part) => part.near).length,
      solid: this.parts.filter((part) => part.solid).length,
      /** zones with their trees one by one */
      trees: this.parts.filter((part) => part.trees).length,
      pictures: this.looks.waiting,
      problem: this.broken,
    }
  }

  /** Metres on the plan from a point of the world to a zone: 0 inside. */
  private static away({ low, high }: ZoneSheet, x: number, z: number) {
    return Math.hypot(Math.max(low[0] - x, 0, x - high[0]), Math.max(low[2] - z, 0, z - high[2]))
  }

  /** what was last wanted before a game: a place chosen after it comes first */
  private goal = 0

  /**
   * The zones within some metres of a point, the nearest first: for the place one is about to begin from, and already
   * while one chooses it. Gives how many were missing.
   */
  async prepare(x: number, z: number, metres: number, progress?: Progress) {
    const goal = ++this.goal
    const away = (part: Part) => City.away(part.sheet, x, z)
    const wanted = this.parts
      .filter((part) => !part.near && away(part) <= metres)
      .sort((one, other) => away(one) - away(other))
    for (const part of wanted) progress?.expect(part.sheet.file.bytes)
    const waiting = [...wanted]
    const fetcher = async () => {
      for (let part = waiting.shift(); part && goal === this.goal; part = waiting.shift()) {
        await this.fetch(part)
        const late = this.arrived.findIndex((one) => one.part === part)
        // it was on its way for who is playing: its turn is now
        if (late >= 0) this.place(part, this.arrived.splice(late, 1)[0].file)
        progress?.arrived(part.sheet.file.bytes)
      }
    }
    await Promise.all(Array.from({ length: AT_ONCE }, fetcher))
    return wanted.length
  }

  /** Its file, once: whoever asks again waits with the first. */
  private fetch(part: Part) {
    part.asked ??= readFile(part.sheet.file)
      .then((file) => {
        this.arrived.push({ part, file })
        this.broken = null
      })
      .finally(() => (part.asked = null))
    return part.asked
  }

  /** What is not needed to begin: the city from afar, the lawn up to the horizon, the trees. */
  async addTheRest() {
    const { far, middle, horizon, crowns, trees } = this.index
    const afar = readZone(await readFile(far))
    for (const skin of afar.skins) {
      const part = this.parts.find((part) => part.sheet.name === skin.name)
      if (!part) continue
      part.far = this.mesh(afar, skin)
      this.group.add(part.far)
      this.choose(part)
    }
    const lawn = readZone(await readFile(horizon))
    for (const skin of lawn.skins) this.group.add(this.mesh(lawn, skin))
    const [kinds, places] = await Promise.all([readFile(crowns), readFile(trees)])
    this.plant(readZone(kinds), new Float32Array(places.buffer, places.byteOffset, places.length / 4))
    const around = readZone(await readFile(middle))
    for (const skin of around.skins) {
      const part = this.parts.find((part) => part.sheet.name === skin.name)
      if (!part) continue
      const mesh = this.mesh(around, skin)
      if (part.ground) part.middle = mesh
      else part.ground = mesh
      this.group.add(mesh)
      this.choose(part)
    }
  }

  /** Of the three ways to draw a zone, the best there is for how far it is. */
  private choose({ near, ground, middle, far, away }: Part) {
    const some = middle !== null && away < AFAR
    if (far) far.visible = !near && !some && away < HAZE
    if (middle) middle.visible = !near && some
    if (ground) {
      ground.visible = near !== null || some
      const low = near ? UNDER : 0
      if (ground.userData.low !== low) {
        ground.position.y += (ground.userData.low ?? 0) - low
        ground.userData.low = low
        ground.updateMatrix()
      }
    }
  }

  private mesh(zone: Zone, skin: Skin) {
    const mesh = new Mesh(skin.geometry, this.looks.of(skin.surface))
    mesh.position.copy(zone.origin)
    mesh.scale.copy(zone.step)
    mesh.matrixAutoUpdate = false
    mesh.updateMatrix()
    return mesh
  }

  /** A zone is here: to the eyes and to the rules. */
  private place(part: Part, file: Uint8Array) {
    if (!part.solid) {
      this.core.addZone(part.number, file)
      part.solid = true
    }
    const zone = readZone(file)
    const near = new Group()
    for (const skin of zone.skins) {
      const mesh = this.mesh(zone, skin)
      const look = skin.surface === null ? undefined : this.index.looks[skin.surface]
      mesh.castShadow = look?.cover === "whole" && !skin.fine
      mesh.receiveShadow = true
      if (skin.fine) part.fine.push(mesh)
      if (look?.cover === "film") mesh.renderOrder = 1
      near.add(mesh)
    }
    near.matrixAutoUpdate = false
    part.near = near
    this.choose(part)
    this.group.add(near)
  }

  private remove(part: Part) {
    if (!part.near) return
    this.group.remove(part.near)
    for (const mesh of part.near.children) (mesh as Mesh).geometry.dispose()
    part.near = null
    part.fine = []
    this.choose(part)
  }

  private plant(crowns: Zone, table: Float32Array) {
    this.crowns = crowns.skins
    this.table = table
    // the numbers of a crown are steps from a corner: that goes before the place of the tree
    this.own.compose(crowns.origin, new Quaternion(), crowns.step)
    this.leaves = this.looks.of(this.index.leaves)
    const ball = new IcosahedronGeometry(1, 1)
    const look = this.index.leaves === null ? undefined : this.index.looks[this.index.leaves]
    const green = new MeshLambertMaterial({ color: new Color(...(look?.mean ?? [1, 1, 1])) })
    /** each crown has its green in its corners */
    const tints = crowns.skins.map(({ geometry }) => meanTint(geometry.getAttribute("color").array))
    /** the ball as large as each crown */
    const round = crowns.skins.map(({ geometry }) => {
      const { boundingBox: box } = geometry
      const [middle, size] = [new Vector3(), new Vector3()]
      box?.getCenter(middle)
      box?.getSize(size).multiplyScalar(0.44)
      return this.own.clone().multiply(new Matrix4().compose(middle, new Quaternion(), size))
    })
    const place = new Matrix4()
    for (const part of this.parts) {
      const [first, count] = part.sheet.trees
      if (!count) continue
      const balls = new InstancedMesh(ball, green, count)
      for (let tree = first; tree < first + count; tree++) {
        const crown = table[tree * 11] * 2 + 1
        balls.setMatrixAt(tree - first, standing(table, tree, place).multiply(round[crown]))
        balls.setColorAt(tree - first, tints[crown])
      }
      this.stand(balls)
      part.balls = balls
    }
  }

  private stand(mesh: InstancedMesh) {
    mesh.computeBoundingSphere()
    mesh.visible = false
    mesh.matrixAutoUpdate = false
    this.group.add(mesh)
  }

  /** The crowns of a zone, each with its leaves. */
  private grow(part: Part) {
    const { table, leaves } = this
    const [first, count] = part.sheet.trees
    if (!leaves) return
    const byCrown = new Map<number, number[]>()
    for (let tree = first; tree < first + count; tree++) {
      const row = byCrown.get(table[tree * 11])
      if (row) row.push(tree)
      else byCrown.set(table[tree * 11], [tree])
    }
    const place = new Matrix4()
    const made: Crowns = { near: [], far: [] }
    for (const [crown, trees] of byCrown) {
      for (const [which, into] of [made.near, made.far].entries()) {
        const skin = this.crowns[crown * 2 + which]
        if (!skin) continue
        const mesh = new InstancedMesh(skin.geometry, leaves, trees.length)
        trees.forEach((tree, at) => mesh.setMatrixAt(at, standing(table, tree, place).multiply(this.own)))
        mesh.castShadow = which === 1
        this.stand(mesh)
        into.push(mesh)
      }
    }
    part.trees = made
  }

  private fell(part: Part) {
    for (const mesh of [...(part.trees?.near ?? []), ...(part.trees?.far ?? [])]) {
      this.group.remove(mesh)
      // only its places: the crown itself is of everybody
      mesh.dispose()
    }
    part.trees = null
  }

  /** What is near changes as one goes: asks for zones, lets others go. `x`, `z`: where the eyes are. */
  follow(x: number, z: number) {
    // one for each time, not to stop the picture
    const next = this.arrived.shift()
    if (next && !next.part.near) this.place(next.part, next.file)
    const bare: Part[] = []
    let busy = 0
    for (const part of this.parts) {
      part.away = City.away(part.sheet, x, z)
      if (part.asked) busy += 1
      if (part.near && part.away > this.reach.near + SLACK) this.remove(part)
      if (part.solid && !part.near && part.away > FORGOTTEN) {
        this.core.dropZone(part.number)
        part.solid = false
      }
      this.choose(part)
      const fine = part.away < this.reach.fine
      for (const mesh of part.fine) mesh.visible = fine
      if (part.balls && !part.trees && part.away < BALLS) bare.push(part)
      if (part.trees && part.away > BALLS + SLACK) this.fell(part)
      const close = part.away < this.reach.crowns
      for (const mesh of part.trees?.near ?? []) mesh.visible = close
      for (const mesh of part.trees?.far ?? []) mesh.visible = !close && part.away < BALLS
      if (part.balls) part.balls.visible = part.away < NO_CROWNS && !(part.trees && part.away < BALLS)
    }
    bare.sort((one, other) => one.away - other.away)
    for (const part of bare.slice(0, TREES_AT_ONCE)) this.grow(part)
    if (busy >= AT_ONCE) return
    const now = performance.now()
    const waits = (part: Part) => this.arrived.some((one) => one.part === part)
    const wanted = this.parts
      .filter((part) => !part.near && !part.asked && part.again < now && part.away < this.reach.near && !waits(part))
      .sort((one, other) => one.away - other.away)
      .slice(0, AT_ONCE - busy)
    for (const part of wanted) {
      this.fetch(part).catch((problem: unknown) => {
        this.broken = problem instanceof Error ? problem.message : String(problem)
        part.again = performance.now() + 3000
      })
    }
  }
}

/** Where a tree of the table stands. */
function standing(table: Float32Array, tree: number, place: Matrix4) {
  const row = table.subarray(tree * 11, tree * 11 + 11)
  return place.compose(
    new Vector3(row[1], row[2], row[3]),
    new Quaternion(row[4], row[5], row[6], row[7]),
    new Vector3(row[8], row[9], row[10]),
  )
}

function meanTint(tints: ArrayLike<number>) {
  const sum = [0, 0, 0]
  for (let corner = 0; corner < tints.length; corner += 4) {
    for (let part = 0; part < 3; part++) sum[part] += tints[corner + part]
  }
  const whole = Math.max(1, tints.length / 4) * 255
  return new Color(sum[0] / whole, sum[1] / whole, sum[2] / whole)
}
