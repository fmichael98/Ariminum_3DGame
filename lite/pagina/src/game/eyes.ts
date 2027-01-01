// From where one looks. On foot the eyes are those of the body, and the rules say where they are. In a car they come
// after it, softly, and never from inside a wall: the same numbers as crates/client/src/chase.rs.

import { MathUtils, type PerspectiveCamera, Quaternion, Vector3 } from "three"
import type { Core, Ride, Shown } from "@/game/core"

const TALL = 1.64
/** seconds one looks aside before the eyes go back ahead */
const PATIENCE = 0.9
const FAST = 42
const WIDER = 0.22
const UP = new Vector3(0, 1, 0)

/** Behind the car, farther behind, on the bonnet: metres behind its middle and over the ground. */
const PERCHES = [{ far: 6.6, high: 3.1 }, { far: 10.5, high: 4.9 }, null]

const wrap = (angle: number) => MathUtils.euclideanModulo(angle + Math.PI, Math.PI * 2) - Math.PI
const clamp = MathUtils.clamp

/** The vertical field of view, in degrees, from the one chosen from side to side. */
const lens = (view: number) => (Math.atan((Math.tan((view * Math.PI) / 360) * 9) / 16) * 360) / Math.PI

export class Eyes {
  private view = 0
  /** where one looks besides ahead: to the left and down */
  private aside = { x: 0, y: 0 }
  private still = PATIENCE
  private yaw: number | null = null
  private slope = 0
  private near = 1
  private rush = 0

  constructor(private readonly core: Core) {}

  next() {
    this.view = (this.view + 1) % PERCHES.length
    this.aside = { x: 0, y: 0 }
  }

  settle() {
    this.aside = { x: 0, y: 0 }
    this.still = PATIENCE
    this.yaw = null
    this.near = 1
  }

  /** In a car the mouse turns the eyes around it (radians to the left and up); a stick says where to look. */
  look(turn: { x: number; y: number }, stick: { x: number; y: number }, seconds: number) {
    if (stick.x || stick.y) {
      this.aside = { x: -stick.x * 2.6, y: -stick.y * 0.6 }
      this.still = PATIENCE
    } else if (Math.hypot(turn.x, turn.y) < 0.004) {
      this.still += seconds
    } else {
      this.still = 0
      this.aside.x = wrap(this.aside.x + turn.x)
      this.aside.y = clamp(this.aside.y - turn.y, -0.35, 0.9)
    }
  }

  place(camera: PerspectiveCamera, shown: Shown, view: number, seconds: number) {
    let wide = lens(view)
    if (shown.car) {
      this.behind(camera, shown.car, seconds)
      const fast = Math.min(1, Math.abs(shown.car.speed) / FAST)
      wide *= 1 + WIDER * fast * fast
    } else {
      const { at, yaw, pitch, aim } = shown.eyes
      camera.position.set(...at)
      camera.quaternion.setFromAxisAngle(UP, yaw).multiply(new Quaternion().setFromAxisAngle(new Vector3(1, 0, 0), pitch))
      this.rush += ((shown.me.sprinting ? 1 : 0) - this.rush) * Math.min(1, seconds * 6)
      const part = aim * aim * (3 - 2 * aim)
      wide *= (1 + 0.07 * this.rush) * (1 - 0.26 * part)
    }
    if (Math.abs(camera.fov - wide) > 0.01) {
      camera.fov = wide
      camera.updateProjectionMatrix()
    }
  }

  private behind(camera: PerspectiveCamera, car: Ride, seconds: number) {
    const soft = (pace: number) => 1 - Math.exp(-pace * seconds)
    if (this.still > PATIENCE) {
      this.aside.x *= 1 - soft(5)
      this.aside.y *= 1 - soft(5)
    }
    const middle = new Vector3(...car.at)
    const turn = new Quaternion(...car.turn)
    const perch = PERCHES[this.view]
    if (!perch) {
      this.yaw = null
      camera.position.copy(new Vector3(0, 1.22, -0.75).applyQuaternion(turn).add(middle))
      camera.quaternion
        .copy(turn)
        .multiply(new Quaternion().setFromAxisAngle(UP, this.aside.x))
        .multiply(new Quaternion().setFromAxisAngle(new Vector3(1, 0, 0), -this.aside.y))
      return
    }
    const wanted = heading(car)
    const before = this.yaw ?? wanted
    this.yaw = wrap(before + wrap(wanted - before) * soft(5.5))
    const nose = new Vector3(0, 0, -1).applyQuaternion(turn)
    this.slope += (clamp(Math.asin(clamp(nose.y, -1, 1)), -0.25, 0.25) - this.slope) * soft(3)
    const aside = { x: this.aside.x, y: this.aside.y - this.slope * 0.8 }
    const quick = Math.max(0, car.speed)

    const roof = middle.clone().addScaledVector(UP, TALL + 0.15)
    const around = new Quaternion().setFromAxisAngle(UP, this.yaw + aside.x)
    // on a sphere around the car, never under its roof
    const far = perch.far + quick * 0.02
    const high = perch.high - TALL - 0.15
    const rise = clamp(Math.atan2(high, far) + aside.y, 0.06, 1.3)
    const back = new Vector3(0, Math.sin(rise), Math.cos(rise)).applyQuaternion(around)
    const out = Math.hypot(far, high)
    const whole = roof.clone().addScaledVector(back, out)
    const room = Math.max(0.15, this.core.freePart(roof.toArray(), whole.toArray()))
    // in at once, out softly: a pillar that goes by does not make it jump
    this.near = room < this.near ? room : this.near + (room - this.near) * soft(3)
    camera.position
      .copy(roof)
      .addScaledVector(back, out * this.near)
      .addScaledVector(UP, (1 - this.near) * 1.1)
    const ahead = new Vector3(0, 0, -(6 + quick * 0.18)).applyQuaternion(around)
    camera.lookAt(middle.clone().add(ahead).addScaledVector(UP, 0.9))
  }
}

/** Behind the car one looks where it points, and a little where it goes: in a slide the street stays in the picture. */
function heading(car: Ride) {
  if (car.speed < 5) return car.yaw
  const going = Math.atan2(-car.velocity[0], car.velocity[1])
  const part = clamp((car.speed - 5) / 10, 0, 1) * 0.35
  return wrap(car.yaw + wrap(going - car.yaw) * part)
}
