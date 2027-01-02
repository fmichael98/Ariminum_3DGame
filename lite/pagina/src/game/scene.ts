// The renderer, the sky, the light of a summer morning and its shadows.

import {
  ACESFilmicToneMapping,
  BackSide,
  Color,
  DirectionalLight,
  Fog,
  HemisphereLight,
  Mesh,
  PCFShadowMap,
  PerspectiveCamera,
  Scene,
  ShaderMaterial,
  SphereGeometry,
  Vector3,
  WebGLRenderer,
} from "three"
import type { Detail } from "@/game/settings"

const HAZE = new Color(0.62, 0.72, 0.83)
/** Half the side of the square with shadows, in metres, and how far one goes before they are made again. */
const SHADED = 90
const AGAIN = 12

export class Stage {
  readonly renderer: WebGLRenderer
  readonly scene = new Scene()
  readonly camera = new PerspectiveCamera(59, 16 / 9, 0.15, 6000)
  private readonly sun = new DirectionalLight(new Color(1, 0.94, 0.84), 3.1)
  private readonly sky: Mesh
  private readonly towards: Vector3
  private shadedAt = new Vector3(Infinity, 0, 0)
  /** part of the pixels that is drawn: less when the card does not keep up */
  private part = 1
  private slow = 0
  private quick = 0

  constructor(
    private readonly canvas: HTMLCanvasElement,
    sun: [number, number, number],
    private readonly detail: Detail,
  ) {
    this.renderer = new WebGLRenderer({
      canvas,
      antialias: detail.smooth,
      powerPreference: "high-performance",
      stencil: false,
    })
    this.renderer.toneMapping = ACESFilmicToneMapping
    this.renderer.toneMappingExposure = 0.78
    this.renderer.info.autoReset = true
    this.towards = new Vector3(...sun).normalize()
    this.scene.fog = new Fog(HAZE, 500, 3200)
    this.sky = new Mesh(new SphereGeometry(5000, 24, 16), skyOf(this.towards))
    this.sky.frustumCulled = false
    this.scene.add(this.sky)
    this.scene.add(new HemisphereLight(new Color(0.66, 0.79, 1), new Color(0.46, 0.4, 0.34), 1.9))
    this.scene.add(this.sun, this.sun.target)
    if (detail.shadows) {
      this.renderer.shadowMap.enabled = true
      this.renderer.shadowMap.type = PCFShadowMap
      // the city stands still: its shadows are made again only when one has gone some way
      this.renderer.shadowMap.autoUpdate = false
      this.sun.castShadow = true
      this.sun.shadow.mapSize.set(detail.shadows, detail.shadows)
      this.sun.shadow.normalBias = 0.12
      this.sun.shadow.bias = -0.0006
      const { camera } = this.sun.shadow
      camera.left = camera.bottom = -SHADED
      camera.right = camera.top = SHADED
      camera.near = 1
      camera.far = 420
    }
    this.fit()
  }

  /** The window has changed. */
  fit() {
    const { clientWidth: width, clientHeight: height } = this.canvas
    this.camera.aspect = width / Math.max(1, height)
    this.camera.updateProjectionMatrix()
    this.renderer.setPixelRatio(Math.min(window.devicePixelRatio, this.detail.pixels) * this.part)
    this.renderer.setSize(width, height, false)
  }

  /** Fewer pixels when frames are slow, more when they are quick: with patience, for each change is a small hiccup. */
  keepUp(seconds: number) {
    this.slow = seconds > 1 / 42 ? this.slow + seconds : Math.max(0, this.slow - seconds)
    this.quick = seconds < 1 / 56 ? this.quick + seconds : 0
    if (this.slow > 1.2 && this.part > 0.5) this.draw(this.part - 0.125)
    else if (this.quick > 12 && this.part < 1) this.draw(this.part + 0.125)
  }

  private draw(part: number) {
    this.part = part
    this.slow = this.quick = 0
    this.fit()
  }

  get pixels() {
    return Math.round(this.part * 100)
  }

  /** How many pixels the picture has from top to bottom. */
  get high() {
    return this.canvas.height
  }

  /** New things have arrived: their shadows are missing. */
  shadeAgain() {
    this.shadedAt.x = Infinity
  }

  render() {
    const { position } = this.camera
    this.sky.position.copy(position)
    if (this.detail.shadows && this.shadedAt.distanceTo(position) > AGAIN) {
      // whole steps of the map of the shadows, or their edges would crawl
      const ahead = this.camera.getWorldDirection(new Vector3()).setY(0).multiplyScalar(SHADED * 0.35)
      this.sun.target.position.copy(position).add(ahead)
      this.sun.position.copy(this.sun.target.position).addScaledVector(this.towards, 220)
      this.sun.target.updateMatrixWorld()
      this.renderer.shadowMap.needsUpdate = true
      this.shadedAt.copy(position)
    }
    this.renderer.render(this.scene, this.camera)
  }

  /** Has the card prepare how things are drawn, aside: the first frame would stop for it. */
  async warm() {
    await this.renderer.compileAsync(this.scene, this.camera)
  }

  dispose() {
    this.renderer.dispose()
  }
}

/** Blue above, pale at the horizon, a glow around the sun. */
function skyOf(towards: Vector3) {
  return new ShaderMaterial({
    side: BackSide,
    depthWrite: false,
    fog: false,
    toneMapped: false,
    uniforms: { towards: { value: towards }, haze: { value: HAZE } },
    vertexShader: `varying vec3 way; void main() { way = position; gl_Position = projectionMatrix * modelViewMatrix * vec4(position, 1.0); }`,
    fragmentShader: `uniform vec3 towards; uniform vec3 haze; varying vec3 way;
      void main() {
        vec3 look = normalize(way);
        float up = max(look.y, 0.0);
        vec3 colour = mix(haze, vec3(0.16, 0.34, 0.68), pow(up, 0.55));
        float sun = max(dot(look, towards), 0.0);
        colour += vec3(1.0, 0.85, 0.6) * (pow(sun, 900.0) * 4.0 + pow(sun, 12.0) * 0.16);
        gl_FragColor = linearToOutputTexel(vec4(colour, 1.0));
      }`,
  })
}
