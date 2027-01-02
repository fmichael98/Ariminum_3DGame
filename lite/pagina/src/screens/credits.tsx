import { Dialog, DialogContent, DialogDescription, DialogHeader, DialogTitle, DialogTrigger } from "@/components/ui/dialog"
import type { Index } from "@/game/city"

const SOURCE = "https://github.com/fmichael98/Ariminum_3DGame"

/** The same things as docs/CREDITI.md, of those that are in this edition. */
const OURS: { what: string; whose: string; licence: string; where?: string }[] = [
  {
    what: "Auto",
    whose: "Nieve5677, «Toyota RAV4 5door 2000» (alleggerita, senza stemmi, ridipinta)",
    licence: "CC BY 4.0",
    where: "https://sketchfab.com/iori308408",
  },
  { what: "Contatti dell'auto", whose: "Rapier, Dimforge", licence: "Apache 2.0", where: "https://rapier.rs" },
  { what: "Disegno", whose: "three.js", licence: "MIT", where: "https://threejs.org" },
  { what: "Interfaccia", whose: "React, shadcn/ui, Radix UI, Sonner, Lucide", licence: "MIT e ISC" },
  { what: "Caratteri", whose: "Geist, Vercel", licence: "SIL OFL 1.1" },
  {
    what: "Città",
    whose: "Rimini3D: OpenStreetMap, Regione Emilia-Romagna, Agenzia delle Entrate, Poly Haven",
    licence: "ODbL, CC BY 4.0, CC0: il testo intero è qui sotto",
    where: "https://github.com/fmichael98/Rimini3D",
  },
]

export function Credits({ index }: { index: Index | null }) {
  return (
    <Dialog>
      <DialogTrigger className="underline-offset-4 hover:underline">Crediti e licenza</DialogTrigger>
      <DialogContent className="sm:max-w-2xl">
        <DialogHeader>
          <DialogTitle>Crediti e licenza</DialogTitle>
          <DialogDescription>
            Ariminum è software libero: GNU General Public License, versione 3 o successiva. Il sorgente è su{" "}
            <a className="text-primary underline" href={SOURCE} target="_blank" rel="noreferrer">
              GitHub
            </a>
            .
          </DialogDescription>
        </DialogHeader>
        <ul className="space-y-2 text-sm">
          {OURS.map(({ what, whose, licence, where }) => (
            <li key={what}>
              <span className="font-medium">{what}.</span>{" "}
              {where ? (
                <a className="underline" href={where} target="_blank" rel="noreferrer">
                  {whose}
                </a>
              ) : (
                whose
              )}
              . <span className="text-muted-foreground">{licence}</span>
            </li>
          ))}
        </ul>
        <p className="text-sm text-muted-foreground">
          Mappa © OpenStreetMap contributors, licenza ODbL. Commit {index?.commit ?? "?"}, pacchetto del {index?.date ?? "?"}.
        </p>
        <pre className="max-h-72 overflow-auto rounded-lg bg-muted p-4 font-sans text-xs whitespace-pre-wrap">
          {index?.credits}
        </pre>
      </DialogContent>
    </Dialog>
  )
}
