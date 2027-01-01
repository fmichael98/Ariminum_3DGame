// The file of a part of the city (crates/lite/src/zone.rs): its numbers go to the graphics card as they are.

import { BufferAttribute, BufferGeometry, Sphere, Vector3 } from "three"

interface Entry {
  name: string
  surface: number | null
  fine: boolean
  stops: boolean
  flat: boolean
  corners: number
  parts: { matter: string; triangles: number }[]
  at: number
}

export interface Skin {
  name: string
  /** the place of its look in the index; null: its tints are its colours */
  surface: number | null
  fine: boolean
  geometry: BufferGeometry
}

export interface Zone {
  /** where the mesh goes, and how large a step is */
  origin: Vector3
  step: Vector3
  skins: Skin[]
}

/** The numbers are on the card: nobody needs them here any more. */
function forget(this: BufferAttribute) {
  this.array = new Uint8Array(0) as never
}

export function readZone(file: Uint8Array): Zone {
  const view = new DataView(file.buffer, file.byteOffset, file.byteLength)
  if (new TextDecoder().decode(file.subarray(0, 4)) !== "ALZ1") throw new Error("non è il file di una zona")
  const length = view.getUint32(4, true)
  const sheet = JSON.parse(new TextDecoder().decode(file.subarray(8, 8 + length))) as {
    origin: [number, number, number]
    step: [number, number, number]
    skins: Entry[]
  }
  const numbers = file.byteOffset + 8 + length
  const skins = sheet.skins.map((entry): Skin => {
    const { corners } = entry
    let at = numbers + entry.at
    const geometry = new BufferGeometry()
    const put = (name: string, array: Uint16Array | Int8Array | Uint8Array | Float32Array, size: number, whole: boolean) => {
      geometry.setAttribute(name, new BufferAttribute(array, size, whole).onUpload(forget))
      at += array.byteLength
    }
    const places = new Uint16Array(file.buffer, at, corners * 4)
    geometry.boundingSphere = around(places)
    put("position", places, 4, false)
    put("normal", new Int8Array(file.buffer, at, corners * 4), 4, true)
    if (!entry.flat) put("uv", new Float32Array(file.buffer, at, corners * 2), 2, false)
    put("color", new Uint8Array(file.buffer, at, corners * 4), 4, true)
    const names = entry.parts.reduce((sum, part) => sum + part.triangles, 0) * 3
    const indices = corners < 65_536 ? new Uint16Array(file.buffer, at, names) : new Uint32Array(file.buffer, at, names)
    geometry.setIndex(new BufferAttribute(indices, 1).onUpload(forget))
    return { name: entry.name, surface: entry.surface, fine: entry.fine, geometry }
  })
  return { origin: new Vector3(...sheet.origin), step: new Vector3(...sheet.step), skins }
}

/** The sphere around some corners, in steps: what is out of sight is not drawn. */
function around(places: Uint16Array) {
  const low = [65_535, 65_535, 65_535]
  const high = [0, 0, 0]
  for (let corner = 0; corner < places.length; corner += 4) {
    for (let axis = 0; axis < 3; axis++) {
      const value = places[corner + axis]
      if (value < low[axis]) low[axis] = value
      if (value > high[axis]) high[axis] = value
    }
  }
  const middle = new Vector3((low[0] + high[0]) / 2, (low[1] + high[1]) / 2, (low[2] + high[2]) / 2)
  return new Sphere(middle, Math.hypot(high[0] - low[0], high[1] - low[1], high[2] - low[2]) / 2)
}
