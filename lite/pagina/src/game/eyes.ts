// From where one looks. On foot the eyes are those of the body, in a car those that come after it: where they are, the
// rules say in both cases. Here they become a camera.

import { Matrix4, type PerspectiveCamera, Quaternion, Vector3 } from "three"
import type { Shown } from "@/game/core"

const UP = new Vector3(0, 1, 0)
const SIDE = new Vector3(1, 0, 0)
const HERE = new Vector3()

/** The vertical field of view, in degrees, from the one chosen from side to side. */
const lens = (view: number) => (Math.atan((Math.tan((view * Math.PI) / 360) * 9) / 16) * 360) / Math.PI

export class Eyes {
  /** running one sees a little wider: how much, from 0 to 1 */
  private rush = 0

  settle() {
    this.rush = 0
  }

  place(camera: PerspectiveCamera, { eyes, me, sight }: Shown, view: number, seconds: number) {
    let wide = lens(view)
    if (sight) {
      camera.position.set(...sight.at)
      camera.quaternion.setFromRotationMatrix(
        new Matrix4().lookAt(HERE, new Vector3(...sight.ahead), new Vector3(...sight.up)),
      )
      wide *= sight.wide
    } else {
      camera.position.set(...eyes.at)
      camera.quaternion
        .setFromAxisAngle(UP, eyes.yaw)
        .multiply(new Quaternion().setFromAxisAngle(SIDE, eyes.pitch))
      this.rush += ((me.sprinting ? 1 : 0) - this.rush) * Math.min(1, seconds * 6)
      const part = eyes.aim * eyes.aim * (3 - 2 * eyes.aim)
      wide *= (1 + 0.07 * this.rush) * (1 - 0.26 * part)
    }
    if (Math.abs(camera.fov - wide) > 0.01) {
      camera.fov = wide
      camera.updateProjectionMatrix()
    }
  }
}
