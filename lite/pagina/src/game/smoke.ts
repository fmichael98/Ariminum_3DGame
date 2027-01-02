// The smoke of the tyres, and the dust: puffs that grow and go. Which tyre, and how much, the rules say. All of them are
// one piece for the card.

import { BufferAttribute, BufferGeometry, NormalBlending, Points, ShaderMaterial, Vector3 } from "three"
import type { Ride } from "@/game/core"

const MOST = 160
/** seconds between two puffs of a tyre */
const EVERY = 0.035
const RUBBER = [0.8, 0.8, 0.82]
const EARTH = [0.45, 0.37, 0.28]

interface Puff {
  age: number
  life: number
  much: number
  at: Vector3
  speed: Vector3
  dust: boolean
}

const between = (low: number, high: number) => low + Math.random() * (high - low)

export class Smoke {
  readonly points: Points<BufferGeometry, ShaderMaterial>
  private puffs: Puff[] = []
  private since = 0
  private readonly places = new BufferAttribute(new Float32Array(MOST * 3), 3)
  /** width in metres, opacity */
  private readonly sizes = new BufferAttribute(new Float32Array(MOST * 2), 2)
  private readonly colours = new BufferAttribute(new Float32Array(MOST * 3), 3)

  constructor() {
    const geometry = new BufferGeometry()
    geometry.setAttribute("position", this.places)
    geometry.setAttribute("size", this.sizes)
    geometry.setAttribute("tint", this.colours)
    const material = new ShaderMaterial({
      transparent: true,
      depthWrite: false,
      blending: NormalBlending,
      uniforms: { high: { value: 720 } },
      vertexShader: `attribute vec2 size; attribute vec3 tint; uniform float high; varying vec4 look;
        void main() {
          vec4 seen = modelViewMatrix * vec4(position, 1.0);
          gl_Position = projectionMatrix * seen;
          gl_PointSize = size.x * high * 0.5 * projectionMatrix[1][1] / max(0.1, -seen.z);
          look = vec4(tint, size.y);
        }`,
      fragmentShader: `varying vec4 look;
        void main() {
          float part = clamp(1.0 - length(gl_PointCoord - 0.5) * 2.0, 0.0, 1.0);
          gl_FragColor = linearToOutputTexel(vec4(look.rgb, look.a * part * part * (3.0 - 2.0 * part)));
        }`,
    })
    this.points = new Points(geometry, material)
    this.points.frustumCulled = false
    this.points.visible = false
    this.points.renderOrder = 2
  }

  clear() {
    this.puffs = []
    this.points.visible = false
  }

  /** `tyre` says where a wheel touches the ground; `high` is how many pixels the picture has. */
  drift(car: Ride | null, tyre: (wheel: number) => Vector3, high: number, seconds: number) {
    this.since += seconds
    if (car?.smoke.length && this.since > EVERY) {
      this.since = 0
      for (const { wheel, much, dust } of car.smoke) {
        if (this.puffs.length >= MOST) this.puffs.shift()
        const speed = new Vector3(between(-0.7, 0.7), between(0.5, 1.1), between(-0.7, 0.7))
        this.puffs.push({ age: 0, life: 1.1 + 0.9 * much, much, at: tyre(wheel), speed, dust })
      }
    }
    if (!this.puffs.length) {
      this.points.visible = false
      return
    }
    this.puffs = this.puffs.filter((puff) => (puff.age += seconds) < puff.life)
    this.puffs.forEach((puff, index) => {
      puff.speed.multiplyScalar(1 - Math.min(1, 4 * seconds))
      puff.at.addScaledVector(puff.speed, seconds)
      const left = 1 - puff.age / puff.life
      this.places.setXYZ(index, puff.at.x, puff.at.y, puff.at.z)
      this.sizes.setXY(index, 0.35 + (1.55 + puff.much) * (1 - left * left), 0.55 * puff.much * left * left)
      const [red, green, blue] = puff.dust ? EARTH : RUBBER
      this.colours.setXYZ(index, red, green, blue)
    })
    this.places.needsUpdate = this.sizes.needsUpdate = this.colours.needsUpdate = true
    this.points.geometry.setDrawRange(0, this.puffs.length)
    this.points.material.uniforms.high.value = high
    this.points.visible = true
  }
}
