// The car as it is seen: its body, its wheels, the shade under it. Where they are, the rules say.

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
const WHEEL_RADIUS = 0.331

export class CarModel {
  readonly group = new Group()
  private readonly wheels: Object3D[] = []
  private readonly rest: Vector3[] = []
  private tails: MeshStandardMaterial | null = null

  static async load() {
    const { scene } = await new GLTFLoader().loadAsync(model)
    return new CarModel(scene)
  }

  private constructor(scene: Object3D) {
    this.group.add(scene, shade())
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
    this.group.position.set(...car.at)
    this.group.quaternion.set(...car.turn)
    this.wheels.forEach((wheel, index) => {
      const [turned, pressed] = car.wheels[index]
      wheel.position.copy(this.rest[index]).setY(WHEEL_RADIUS + pressed)
      wheel.quaternion
        .setFromAxisAngle(UP, index < 2 ? -car.steer : 0)
        .multiply(new Quaternion().setFromAxisAngle(SIDE, -turned))
    })
    this.tails?.emissive.setRGB(car.braking ? 2.6 : 0, 0, 0)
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
    new PlaneGeometry(2.6, 5.1).rotateX(-Math.PI / 2),
    new MeshBasicMaterial({
      map: new CanvasTexture(canvas),
      transparent: true,
      depthWrite: false,
      polygonOffset: true,
      polygonOffsetFactor: -2,
      polygonOffsetUnits: -8,
    }),
  )
  plane.position.set(0, 0.035, 0.08)
  return plane
}
