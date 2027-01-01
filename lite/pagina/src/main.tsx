import { StrictMode } from "react"
import { createRoot } from "react-dom/client"
import "@/index.css"
import { Engine } from "@/game/engine"
import { App } from "@/screens/app"

const canvas = document.querySelector<HTMLCanvasElement>("#scene")
const root = document.querySelector("#root")
if (canvas && root) {
  const engine = new Engine(canvas)
  if (new URLSearchParams(location.search).has("prova")) Object.assign(window, { ariminum: engine })
  createRoot(root).render(
    <StrictMode>
      <App engine={engine} />
    </StrictMode>,
  )
  void engine.open()
}
