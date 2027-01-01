import { StrictMode } from "react"
import { createRoot } from "react-dom/client"
import "@/index.css"
import { Panel } from "@/admin/panel"
import { Toaster } from "@/components/ui/sonner"

const root = document.querySelector("#root")
if (root) {
  createRoot(root).render(
    <StrictMode>
      <Panel />
      <Toaster />
    </StrictMode>,
  )
}
