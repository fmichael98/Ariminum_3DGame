import { DownloadIcon, TriangleAlertIcon } from "lucide-react"
import { useState } from "react"
import { Button } from "@/components/ui/button"
import { Dialog, DialogContent, DialogDescription, DialogHeader, DialogTitle, DialogTrigger } from "@/components/ui/dialog"
import { api, day, type Downloads as Told, errorText, megabytes } from "@/lib/api"

/** The game for Windows and the map in use, to take home. */
export function Downloads({ admin }: { admin: boolean }) {
  const [told, setTold] = useState<Told | null>(null)
  const [problem, setProblem] = useState("")
  const look = () => {
    setProblem("")
    api<Told>("/api/downloads").then(setTold, (problem: unknown) => setProblem(errorText(problem)))
  }
  const { game, map } = told ?? {}
  return (
    <Dialog onOpenChange={(open) => open && look()}>
      <DialogTrigger asChild>
        <Button variant="outline" size="lg">
          <DownloadIcon /> Scarica per Windows
        </Button>
      </DialogTrigger>
      <DialogContent className="sm:max-w-xl">
        <DialogHeader>
          <DialogTitle>Scarica per Windows</DialogTitle>
          <DialogDescription>
            Il gioco completo: avversari, notte, suoni. Serve un PC con una buona scheda video. Scarica i due zip e
            scompattali; metti la cartella <b>rimini-mappa</b> accanto ad <b>Ariminum.exe</b>, e avvialo.
          </DialogDescription>
        </DialogHeader>
        {problem && <p className="text-sm text-destructive" role="alert">{problem}</p>}
        {told && (
          <div className="grid gap-3">
            <Thing
              name="Il gioco"
              facts={game ? [game.version && `versione ${game.version}`, game.commit, day(game.date)] : []}
              bytes={game?.bytes ?? null}
              address={game?.address}
              missing="Su questo server non c'è."
            />
            <Thing
              name="La mappa"
              facts={map ? [`commit ${map.commit}`, day(map.date)] : []}
              bytes={map?.bytes ?? null}
              address={map?.address}
              missing={
                admin
                  ? "Di quella in uso non c'è l'originale: carica di nuovo la mappa dal pannello per renderla scaricabile."
                  : "Quella in uso non si può ancora scaricare: chi amministra deve caricarla di nuovo dal pannello."
              }
            />
            {!told.opens && (
              <p className="flex gap-2 text-sm text-warn" role="alert">
                <TriangleAlertIcon className="mt-0.5 size-4 shrink-0" />
                Questo gioco non apre questa mappa: è di un altro formato. Serve un gioco più recente, che chi amministra
                può caricare dal pannello.
              </p>
            )}
            <p className="text-xs text-muted-foreground">
              Se il download si interrompe, il browser lo riprende da dove era. Mappa © OpenStreetMap contributors (ODbL),
              Regione Emilia-Romagna e Agenzia delle Entrate (CC BY 4.0), materiali Poly Haven (CC0): l'elenco intero è in
              CREDITI.md, dentro lo zip. Il gioco è GPL 3 o successiva, il sorgente è su{" "}
              <a className="underline" href="https://github.com/fmichael98/Ariminum_3DGame" target="_blank" rel="noreferrer">
                GitHub
              </a>
              .
            </p>
          </div>
        )}
      </DialogContent>
    </Dialog>
  )
}

function Thing({ name, facts, bytes, address, missing }: {
  name: string
  facts: string[]
  bytes: number | null
  address: string | undefined
  missing: string
}) {
  return (
    <div className="flex flex-wrap items-center gap-x-4 gap-y-2 rounded-lg border px-4 py-3">
      <div className="min-w-0 grow basis-60">
        <div className="font-medium">{name}</div>
        <p className="text-sm text-muted-foreground">{facts.filter(Boolean).join(" · ")}</p>
        {bytes === null && <p className="text-sm">{missing}</p>}
      </div>
      {bytes !== null && (
        <Button asChild>
          <a href={address} download>
            <DownloadIcon /> Scarica, {megabytes(bytes)}
          </a>
        </Button>
      )}
    </div>
  )
}
