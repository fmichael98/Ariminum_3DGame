// The targets, and what a shot leaves: a streak in the air and a mark where it ended. Where things are and what was
// hit, the rules say.

import {
  BoxGeometry,
  CircleGeometry,
  Group,
  InstancedMesh,
  Matrix4,
  Mesh,
  MeshBasicMaterial,
  MeshLambertMaterial,
  Quaternion,
  Shape,
  ShapeGeometry,
  Vector3,
  DoubleSide,
} from "three"
import type { Happened, Targets } from "@/game/core"

/** As in crates/domain/src/target.rs: half width, bottom and top of the torso; middle and radius of the head. */
const TORSO = [0.24, 0.55, 1.42] as const
const HEAD = [1.58, 0.13] as const
const MARKS = 60
const UP = new Vector3(0, 1, 0)

function silhouette() {
  const [half, low, high] = TORSO
  const shape = new Shape()
  shape.moveTo(-half, low)
  shape.lineTo(half, low)
  shape.lineTo(half, high - 0.05)
  shape.lineTo(half - 0.05, high)
  shape.lineTo(0.07, high)
  shape.absarc(0, HEAD[0], HEAD[1], -Math.PI / 2 + 0.55, Math.PI * 1.5 - 0.55, false)
  shape.lineTo(-0.07, high)
  shape.lineTo(0.05 - half, high)
  shape.lineTo(-half, high - 0.05)
  return new ShapeGeometry(shape)
}

export class RangeView {
  readonly group = new Group()
  private readonly boards: Group[] = []
  private readonly plate = silhouette()
  private readonly leg = new BoxGeometry(0.035, TORSO[1] + 0.1, 0.02)
  private readonly paint = new MeshLambertMaterial({ color: 0xe04d14, side: DoubleSide })
  private readonly iron = new MeshLambertMaterial({ color: 0x292a2c })
  private readonly marks = new InstancedMesh(
    new CircleGeometry(0.035, 8),
    new MeshBasicMaterial({ color: 0x1b1917, polygonOffset: true, polygonOffsetFactor: -2, polygonOffsetUnits: -8 }),
    MARKS,
  )
  private made = 0
  private readonly streak = new Mesh(
    new BoxGeometry(0.02, 0.02, 1),
    new MeshBasicMaterial({ color: 0xffd9a0, transparent: true }),
  )
  private glow = 0

  constructor() {
    this.marks.count = 0
    this.marks.frustumCulled = false
    this.streak.visible = false
    this.group.add(this.marks, this.streak)
  }

  clear() {
    this.made = this.marks.count = 0
    this.show(null)
  }

  show(range: Targets | null) {
    const targets = range?.targets ?? []
    while (this.boards.length < targets.length) this.boards.push(this.board())
    this.boards.forEach((board, index) => {
      const target = targets[index]
      board.visible = target !== undefined
      if (!target) return
      const [x, y, z, yaw, raised] = target
      board.position.set(x, y + 0.02, z)
      board.quaternion
        .setFromAxisAngle(UP, yaw)
        .multiply(new Quaternion().setFromAxisAngle(new Vector3(1, 0, 0), ((1 - raised) * Math.PI) / 2))
    })
  }

  private board() {
    const board = new Group()
    board.add(new Mesh(this.plate, this.paint))
    for (const side of [-0.12, 0.12]) {
      const leg = new Mesh(this.leg, this.iron)
      leg.position.set(side, (TORSO[1] + 0.1) / 2, 0.02)
      board.add(leg)
    }
    this.group.add(board)
    return board
  }

  happened(events: Happened[]) {
    for (const event of events) {
      if (event.what !== "shot") continue
      const from = new Vector3(...event.from)
      if (event.to) {
        const to = new Vector3(...event.to)
        const way = to.clone().sub(from)
        const start = Math.min(1.2, way.length() * 0.3)
        // from under the eyes, where the muzzle would be
        const muzzle = from.addScaledVector(way.clone().normalize(), start).addScaledVector(UP, -0.12)
        this.streak.position.copy(muzzle).lerp(to, 0.5)
        this.streak.scale.set(1, 1, Math.max(0.1, muzzle.distanceTo(to)))
        this.streak.lookAt(to)
        this.glow = 1
        if (event.normal) this.mark(to, new Vector3(...event.normal))
      }
    }
  }

  private mark(at: Vector3, normal: Vector3) {
    const turn = new Quaternion().setFromUnitVectors(new Vector3(0, 0, 1), normal)
    const place = new Matrix4().compose(at.addScaledVector(normal, 0.01), turn, new Vector3(1, 1, 1))
    this.marks.setMatrixAt(this.made % MARKS, place)
    this.marks.instanceMatrix.needsUpdate = true
    this.made += 1
    this.marks.count = Math.min(MARKS, this.made)
  }

  fade(seconds: number) {
    this.glow = Math.max(0, this.glow - seconds * 12)
    this.streak.visible = this.glow > 0
    ;(this.streak.material as MeshBasicMaterial).opacity = this.glow * 0.7
  }
}
