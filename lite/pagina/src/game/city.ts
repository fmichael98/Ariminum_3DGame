// The city that arrives a little at a time: near, its zones as they are; far, a light copy of each. The same file of a
// zone goes to the rules, that take from it what stops a shot.

import { Color, Group, IcosahedronGeometry, InstancedMesh, Matrix4, Mesh, MeshLambertMaterial, Quaternion, Vector3 } from "three"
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
/** From here on a zone is drawn as it is from afar, in metres. */
const AFAR = 450
/** From here on a crown is a ball of leaves; from there on it is not drawn. */
const BALLS = 240
const NO_CROWNS = 1600
/** Farther than this all is haze (see `scene.ts`): of a wide city one does not draw what is not seen. */
const HAZE = 3200
/** Under a zone that is near stays its coarse ground, this much lower: between two slabs one would see the sky. */
const UNDER = 0.45
/** Zones that are asked for at once. */
const AT_ONCE = 4

interface Part {
  sheet: ZoneSheet
  /** drawn as it is */
  near: Group | null
  fine: Mesh[]
  /** drawn from some way off: the ground, and the rest */
  ground: Mesh | null
  middle: Mesh | null
  /** drawn from afar */
  far: Mesh | null
  trees: { near: InstancedMesh[]; far: InstancedMesh[]; balls: InstancedMesh } | null
  asked: AbortController | null
  /** the rules have it */
  solid: boolean
  away: number
}

export class City {
  readonly group = new Group()
  private readonly looks: Looks
  private readonly parts: Part[]
  private crowns: Skin[] = []
  private crownScale = new Vector3(1, 1, 1)
  private crownOrigin = new Vector3()
  /** zones whose file is here and waits its turn: one for each frame, not to stop the picture */
  private readonly arrived: { part: Part; file: Uint8Array }[] = []
  private broken: string | null = null

  constructor(
    readonly index: Index,
    private readonly core: Core,
    public reach: Reach,
    sharp: number,
  ) {
    this.looks = new Looks(index.looks, sharp)
    this.parts = index.zones.map((sheet) => ({
      sheet,
      near: null,
      fine: [],
      ground: null,
      middle: null,
      far: null,
      trees: null,
      asked: null,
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
      pictures: this.looks.waiting,
      problem: this.broken,
    }
  }

  /** Metres on the plan from a point of the world to a zone: 0 inside. */
  private static away({ low, high }: ZoneSheet, x: number, z: number) {
    return Math.hypot(Math.max(low[0] - x, 0, x - high[0]), Math.max(low[2] - z, 0, z - high[2]))
  }

  /** The zones within some metres of a point, before the game begins there. */
  async prepare(x: number, z: number, metres: number, progress: Progress) {
    const wanted = this.parts.filter((part) => !part.near && City.away(part.sheet, x, z) <= metres)
    for (const part of wanted) progress.expect(part.sheet.file.bytes)
    await Promise.all(
      wanted.map(async (part) => {
        const file = await readFile(part.sheet.file, progress)
        if (!part.near) this.place(part, file)
      }),
    )
  }

  /** What is not needed to begin: the city from afar, the lawn up to the horizon, the trees. */
  async addTheRest(seats: Promise<[Uint8Array, Uint8Array]>) {
    const { far, middle, horizon } = this.index
    const [crowns, trees] = await seats
    this.plant(readZone(crowns), new Float32Array(trees.buffer, trees.byteOffset, trees.length / 4))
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
      this.core.addZone(file)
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
    this.crownScale.copy(crowns.step)
    this.crownOrigin.copy(crowns.origin)
    // the numbers of a crown are steps from a corner: that goes before the place of the tree
    const own = new Matrix4().compose(this.crownOrigin, new Quaternion(), this.crownScale)
    const place = new Matrix4()
    const material = this.looks.of(this.index.leaves)
    const ball = new IcosahedronGeometry(1, 1)
    const leaves = this.index.leaves === null ? undefined : this.index.looks[this.index.leaves]
    const green = new MeshLambertMaterial({ color: new Color(...(leaves?.mean ?? [1, 1, 1])) })
    /** each crown has its green in its corners */
    const tints = crowns.skins.map(({ geometry }) => meanTint(geometry.getAttribute("color").array))
    /** the ball as large as each crown */
    const round = crowns.skins.map(({ geometry }) => {
      const { boundingBox: box } = geometry
      const [middle, size] = [new Vector3(), new Vector3()]
      box?.getCenter(middle)
      box?.getSize(size).multiplyScalar(0.44)
      return own.clone().multiply(new Matrix4().compose(middle, new Quaternion(), size))
    })
    for (const part of this.parts) {
      const [first, count] = part.sheet.trees
      const byCrown = new Map<number, number[]>()
      for (let tree = first; tree < first + count; tree++) {
        const crown = table[tree * 11]
        const row = byCrown.get(crown)
        if (row) row.push(tree)
        else byCrown.set(crown, [tree])
      }
      const balls = new InstancedMesh(ball, green, count)
      const near: InstancedMesh[] = []
      const far: InstancedMesh[] = []
      for (let tree = first; tree < first + count; tree++) {
        const crown = table[tree * 11] * 2 + 1
        balls.setMatrixAt(tree - first, standing(table, tree, place).multiply(round[crown]))
        balls.setColorAt(tree - first, tints[crown])
      }
      for (const [crown, trees] of byCrown) {
        for (const [which, into] of [near, far].entries()) {
          const skin = this.crowns[crown * 2 + which]
          if (!skin) continue
          const mesh = new InstancedMesh(skin.geometry, material, trees.length)
          trees.forEach((tree, at) => mesh.setMatrixAt(at, standing(table, tree, place).multiply(own)))
          mesh.castShadow = which === 1
          into.push(mesh)
        }
      }
      for (const mesh of [balls, ...near, ...far]) {
        mesh.computeBoundingSphere()
        mesh.visible = false
        mesh.matrixAutoUpdate = false
        this.group.add(mesh)
      }
      part.trees = { near, far, balls }
    }
  }

  /** What is near changes as one goes: asks for zones, lets others go. `x`, `z`: where the eyes are. */
  follow(x: number, z: number) {
    const next = this.arrived.shift()
    if (next && !next.part.near) this.place(next.part, next.file)
    let busy = 0
    for (const part of this.parts) {
      part.away = City.away(part.sheet, x, z)
      if (part.asked) busy += 1
      if (part.near && part.away > this.reach.near + SLACK) this.remove(part)
      this.choose(part)
      const fine = part.away < this.reach.fine
      for (const mesh of part.fine) mesh.visible = fine
      if (part.trees) {
        const close = part.away < this.reach.crowns
        for (const mesh of part.trees.near) mesh.visible = close
        for (const mesh of part.trees.far) mesh.visible = !close && part.away < BALLS
        part.trees.balls.visible = part.away >= BALLS && part.away < NO_CROWNS
      }
    }
    if (busy >= AT_ONCE) return
    const waits = (part: Part) => this.arrived.some((one) => one.part === part)
    const wanted = this.parts
      .filter((part) => !part.near && !part.asked && part.away < this.reach.near && !waits(part))
      .sort((one, other) => one.away - other.away)
      .slice(0, AT_ONCE - busy)
    for (const part of wanted) {
      const asked = new AbortController()
      part.asked = asked
      readFile(part.sheet.file, undefined, asked.signal)
        .then((file) => this.arrived.push({ part, file }))
        .catch((problem: unknown) => {
          this.broken = problem instanceof Error ? problem.message : String(problem)
        })
        .finally(() => {
          // after a failure a zone is asked for again, without haste
          setTimeout(() => (part.asked = null), this.broken ? 3000 : 0)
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
