// How the surfaces of the city look: one material each, shared by every zone. Pictures come when they are first needed;
// until then a surface has the colour it has from afar.

import {
  Color,
  DoubleSide,
  LinearFilter,
  LinearMipmapLinearFilter,
  type Material,
  MeshLambertMaterial,
  RepeatWrapping,
  SRGBColorSpace,
  type Texture,
  TextureLoader,
} from "three"
import { address, type FileName } from "@/game/files"
import { weave, type Woven } from "@/game/weave"

export interface Look {
  name: string
  base: [number, number, number, number]
  mean: [number, number, number]
  roughness: number
  cover: "whole" | "cut" | "film"
  picture: FileName | null
  /** how it is kept from being seen to come back; not in cities cooked before 0.4.0 */
  weave?: Woven
}

export class Looks {
  private readonly made = new Map<number, Material>()
  private readonly loader = new TextureLoader()
  /** the city from afar: its colours are in its corners */
  readonly afar = new MeshLambertMaterial({ vertexColors: true })

  constructor(
    private readonly looks: Look[],
    private readonly sharp: number,
    private readonly light: boolean,
  ) {}

  of(surface: number | null): Material {
    const look = surface === null ? undefined : this.looks[surface]
    if (surface === null || !look) return this.afar
    let material = this.made.get(surface)
    if (!material) {
      material = this.make(look)
      this.made.set(surface, material)
    }
    return material
  }

  /** How many pictures are still on their way. */
  waiting = 0

  private make(look: Look) {
    const [red, green, blue, opacity] = look.base
    const material = new MeshLambertMaterial({ vertexColors: true, color: new Color(...look.mean) })
    if (look.weave) weave(material, look.weave, this.light)
    if (look.cover === "cut") {
      // the normals of leaves say how the crown faces, not the card
      material.side = DoubleSide
      material.alphaTest = 0.5
      material.visible = !look.picture
    }
    if (look.cover === "film") {
      material.transparent = true
      material.depthWrite = false
      material.polygonOffset = true
      material.polygonOffsetFactor = -1
      material.polygonOffsetUnits = -4
      // a veil without its picture would be a stain
      material.visible = !look.picture
    }
    if (look.name === "water" || look.name === "shallows") {
      material.transparent = opacity < 1
      material.opacity = opacity
    }
    if (look.picture) {
      this.waiting += 1
      const ready = (picture: Texture) => {
        picture.colorSpace = SRGBColorSpace
        picture.wrapS = picture.wrapT = RepeatWrapping
        picture.flipY = false
        picture.anisotropy = this.sharp
        picture.minFilter = LinearMipmapLinearFilter
        picture.magFilter = LinearFilter
        material.map = picture
        material.color.setRGB(red, green, blue)
        material.visible = true
        material.needsUpdate = true
        this.waiting -= 1
      }
      this.loader.load(address(look.picture), ready, undefined, () => {
        // without its picture a surface is plain: seen, not fatal
        material.visible = look.cover !== "film"
        this.waiting -= 1
      })
    }
    return material
  }
}
