// The car as it is seen: its body, its wheels, the shade under it. Where they are, the rules say. The model is as large
// as the car of the rules (crates/map/tests/auto.rs).

import {
  CanvasTexture,
  Group,
  Mesh,
  MeshBasicMaterial,
  MeshStandardMaterial,
  type Object3D,
  PlaneGeometry,
  Quaternion,
  Vector3,
} from "three"
import { GLTFLoader } from "three/addons/loaders/GLTFLoader.js"
import model from "@/models/rav4.glb?url"
import type { Ride } from "@/game/core"

const UP = new Vector3(0, 1, 0)
const SIDE = new Vector3(1, 0, 0)

export class CarModel {
  readonly group = new Group()
  private readonly body = new Group()
  private readonly shade = shade()
  private readonly wheels: Object3D[] = []
  private readonly rest: Vector3[] = []
  private tails: MeshStandardMaterial | null = null

  static async load() {
    const { scene } = await new GLTFLoader().loadAsync(model)
    return new CarModel(scene)
  }

  private constructor(scene: Object3D) {
    this.body.add(scene)
    this.group.add(this.body, this.shade)
    for (let wheel = 1; wheel <= 4; wheel++) {
      const part = scene.getObjectByName(`RUOTA_${wheel}`)
      if (!part) throw new Error(`il modello dell'auto non ha la ruota ${wheel}`)
      this.wheels.push(part)
      this.rest.push(part.position.clone())
    }
    scene.traverse((part) => {
      if (part instanceof Mesh && part.material instanceof MeshStandardMaterial) {
        part.receiveShadow = false
        if (part.material.name === "STOP") this.tails = part.material
      }
    })
    this.group.visible = false
  }

  show(car: Ride | null) {
    this.group.visible = car !== null
    if (!car) return
    this.body.position.set(...car.at)
    this.body.quaternion.set(...car.turn)
    this.wheels.forEach((wheel, index) => {
      const [turned, pressed] = car.wheels[index]
      wheel.position.copy(this.rest[index]).setY(this.rest[index].y + pressed)
      wheel.quaternion
        .setFromAxisAngle(UP, index < 2 ? -car.steer : 0)
        .multiply(new Quaternion().setFromAxisAngle(SIDE, -turned))
    })
    this.tails?.emissive.setRGB(car.braking ? 2.6 : 0, 0, 0)
    this.lay(car)
  }

  /** Where a tyre touches the ground. */
  readonly tyre = (wheel: number) => {
    const { x, z } = this.rest[wheel]
    const at = new Vector3(x, 0, z).applyQuaternion(this.body.quaternion).add(this.body.position)
    return at.setY(at.y + 0.15)
  }

  /** The shade lies on the ground, where the wheels are: in the air, or with the car on a side, it stays there. */
  private lay(car: Ride) {
    const [frontLeft, frontRight, rearLeft, rearRight] = this.rest.map(({ x, z }, index) => {
      const lift = new Vector3(x, 0, z).applyQuaternion(this.body.quaternion).y
      return car.at[1] + car.wheels[index][1] + lift
    })
    const [front, rear] = [(frontLeft + frontRight) / 2, (rearLeft + rearRight) / 2]
    const [left, right] = [(frontLeft + rearLeft) / 2, (frontRight + rearRight) / 2]
    const [wide, long] = [this.rest[1].x - this.rest[0].x, this.rest[2].z - this.rest[0].z]
    this.shade.visible = new Vector3(0, 1, 0).applyQuaternion(this.body.quaternion).y > 0.3
    this.shade.position.set(car.at[0], (front + rear) / 2 + 0.035, car.at[2])
    this.shade.quaternion
      .setFromAxisAngle(UP, car.yaw)
      .multiply(new Quaternion().setFromAxisAngle(SIDE, Math.atan((front - rear) / long)))
      .multiply(new Quaternion().setFromAxisAngle(new Vector3(0, 0, 1), Math.atan((right - left) / wide)))
  }
}

/** The city has shadows that stand still, and a car without one floats over the street. */
function shade() {
  const canvas = document.createElement("canvas")
  canvas.width = canvas.height = 64
  const pen = canvas.getContext("2d")
  if (pen) {
    pen.filter = "blur(7px)"
    pen.fillStyle = "rgba(0,0,0,0.85)"
    pen.fillRect(13, 10, 38, 44)
  }
  const plane = new Mesh(
    // the spare wheel makes it longer behind
    new PlaneGeometry(2.6, 5.1).rotateX(-Math.PI / 2).translate(0, 0, 0.08),
    new MeshBasicMaterial({
      map: new CanvasTexture(canvas),
      transparent: true,
      depthWrite: false,
      polygonOffset: true,
      polygonOffsetFactor: -2,
      polygonOffsetUnits: -8,
    }),
  )
  return plane
}
