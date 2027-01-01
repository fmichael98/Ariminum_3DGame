// Makes the models of the game light enough for a page: fewer triangles, numbers in two bytes, small pictures.
// From ../../assets to src/models (not in the repository: made again by every build).
import { mkdir, stat } from "node:fs/promises"
import path from "node:path"
import { NodeIO } from "@gltf-transform/core"
import { ALL_EXTENSIONS } from "@gltf-transform/extensions"
import { dedup, prune, quantize, simplify, weld } from "@gltf-transform/functions"
import { MeshoptSimplifier } from "meshoptimizer"

const here = import.meta.dirname
const from = path.resolve(here, "../../../assets")
const to = path.resolve(here, "../src/models")

// name, and which part of the triangles stays; `error` is a part of the size of each mesh
const MODELS = [["veicoli/rav4.glb", "rav4.glb", 0.16, 0.002]]

const triangles = (document) =>
  document.getRoot().listMeshes().flatMap((mesh) => mesh.listPrimitives())
    .reduce((sum, primitive) => sum + (primitive.getIndices()?.getCount() ?? 0) / 3, 0)

await MeshoptSimplifier.ready
await mkdir(to, { recursive: true })
const io = new NodeIO().registerExtensions(ALL_EXTENSIONS)
for (const [source, name, ratio, error] of MODELS) {
  const document = await io.read(path.join(from, source))
  const before = triangles(document)
  await document.transform(
    dedup(),
    weld(),
    simplify({ simplifier: MeshoptSimplifier, ratio, error }),
    prune(),
    quantize({ quantizePosition: 14, quantizeNormal: 8 }),
  )
  const file = path.join(to, name)
  await io.write(file, document)
  const { size } = await stat(file)
  console.log(`${name}: ${before} -> ${triangles(document)} triangles, ${(size / 1e6).toFixed(2)} MB`)
}
