import { useEffect, useRef } from "react"
import type { Index } from "@/game/city"
import type { Shown } from "@/game/core"
import type { Engine } from "@/game/engine"
import { address } from "@/game/files"
import { cn } from "@/lib/utils"

/** Metres from the middle to the edge of the small map. */
const AROUND = 110

/** The city from above: a corner that turns with who plays, or the whole with north upwards. */
export function MapView({ engine, plan, large }: { engine: Engine; plan: Index["plan"]; large: boolean }) {
  const canvas = useRef<HTMLCanvasElement>(null)
  useEffect(() => {
    const picture = new Image()
    picture.src = address(plan.file)
    const draw = (shown: Shown) => {
      const pen = canvas.current?.getContext("2d")
      if (!canvas.current || !pen || !picture.complete || !picture.naturalWidth) return
      paint(canvas.current, pen, picture, plan, shown, large)
    }
    engine.frames.add(draw)
    return () => void engine.frames.delete(draw)
  }, [engine, plan, large])
  return (
    <canvas
      ref={canvas}
      aria-label="Mappa"
      className={cn(
        "absolute shadow-lg",
        large
          ? "top-1/2 left-1/2 h-[82vh] w-[82vw] -translate-1/2 rounded-xl border bg-background/90"
          : "top-5 right-5 size-44 rounded-full border-2 border-white/60",
      )}
    />
  )
}

function paint(
  canvas: HTMLCanvasElement,
  pen: CanvasRenderingContext2D,
  picture: HTMLImageElement,
  plan: Index["plan"],
  shown: Shown,
  large: boolean,
) {
  const sharp = Math.min(2, window.devicePixelRatio)
  const width = Math.round(canvas.clientWidth * sharp)
  const height = Math.round(canvas.clientHeight * sharp)
  if (canvas.width !== width || canvas.height !== height) Object.assign(canvas, { width, height })
  const at = shown.car?.at ?? shown.eyes.at
  const yaw = shown.car?.yaw ?? shown.eyes.yaw
  const [wide, high] = plan.metres
  const [west, north] = plan.corner
  // metres from the north-west corner: east, south
  const here = [at[0] - west, at[2] + north] as const
  const scale = large ? Math.min(width / wide, height / high) * 0.96 : width / 2 / AROUND
  pen.setTransform(1, 0, 0, 1, 0, 0)
  pen.clearRect(0, 0, width, height)
  pen.translate(width / 2, height / 2)
  if (!large) pen.rotate(yaw)
  const middle = large ? ([wide / 2, high / 2] as const) : here
  pen.scale(scale, scale)
  pen.translate(-middle[0], -middle[1])
  pen.imageSmoothingQuality = "high"
  pen.drawImage(picture, 0, 0, wide, high)
  // who plays: an arrow
  pen.translate(here[0], here[1])
  pen.rotate(-yaw)
  const size = (9 * sharp) / scale
  pen.beginPath()
  pen.moveTo(0, -size)
  pen.lineTo(size * 0.7, size * 0.8)
  pen.lineTo(0, size * 0.4)
  pen.lineTo(-size * 0.7, size * 0.8)
  pen.closePath()
  pen.fillStyle = "#d9480f"
  pen.strokeStyle = "#fff"
  pen.lineWidth = (2 * sharp) / scale
  pen.stroke()
  pen.fill()
}
