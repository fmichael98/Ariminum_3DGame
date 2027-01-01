import path from "node:path"
import { defineConfig } from "vite"
import react from "@vitejs/plugin-react"
import tailwindcss from "@tailwindcss/vite"

// Two pages: the game, and the panel of who looks after it. The city (`dati/`) is not built here: lite/citta.sh cooks it and lite/pacchetto.sh puts it beside.
export default defineConfig({
  plugins: [react(), tailwindcss()],
  resolve: { alias: { "@": path.resolve(import.meta.dirname, "src") } },
  build: {
    outDir: "dist",
    emptyOutDir: true,
    target: "es2022",
    rollupOptions: {
      input: {
        index: path.resolve(import.meta.dirname, "index.html"),
        admin: path.resolve(import.meta.dirname, "admin.html"),
      },
    },
    // the core and the models always as files: inlined they could not be kept by the browser
    assetsInlineLimit: 0,
    chunkSizeWarningLimit: 1500,
  },
})
