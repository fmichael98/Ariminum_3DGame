import { useCallback, useEffect, useRef, useState } from "react"
import { toast } from "sonner"
import { Bar, Drop } from "@/admin/drop"
import { Badge } from "@/components/ui/badge"
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card"
import { Spinner } from "@/components/ui/spinner"
import { api, day, errorText, megabytes, send, type WindowsGame } from "@/lib/api"

interface Told {
  game: WindowsGame | null
  free: number | null
  longest: number
}

/** The game for Windows that everybody can download, and a more recent one in its place. */
export function WindowsSection() {
  const [told, setTold] = useState<Told | null>(null)
  const [gone, setGone] = useState<number | null>(null)
  const sending = useRef<AbortController | null>(null)
  const load = useCallback(async () => {
    try {
      setTold(await api<Told>("/api/admin/windows"))
    } catch (problem) {
      toast.error(errorText(problem))
    }
  }, [])
  useEffect(() => void load(), [load])

  const take = async (file: File) => {
    if (!told || sending.current) return
    if (!/\.zip$/i.test(file.name)) return void toast.error("Serve uno zip: quello del gioco per Windows")
    if (file.size > told.longest) return void toast.error(`Il gioco può pesare al massimo ${megabytes(told.longest)}`)
    const stop = new AbortController()
    sending.current = stop
    setGone(0)
    try {
      await send("/api/admin/windows", file, setGone, stop.signal)
      toast.success("Fatto: chi scarica adesso trova questo")
    } catch (problem) {
      toast.error(errorText(problem))
    }
    sending.current = null
    setGone(null)
    void load()
  }

  if (!told) return <Spinner className="mx-auto my-16 size-6" />
  const { game } = told
  return (
    <div className="grid gap-4">
      <Card>
        <CardHeader>
          <CardTitle>Il gioco per Windows</CardTitle>
          <CardDescription>
            Chiunque abbia fatto l'accesso lo scarica dal menu del gioco, con la mappa in uso. Arriva con gli aggiornamenti
            di Ariminum; se ne carichi uno, vale il più recente.
          </CardDescription>
        </CardHeader>
        <CardContent>
          {game ? (
            <div>
              <div className="flex flex-wrap items-center gap-2">
                <span className="text-lg font-medium">{game.version ? `Versione ${game.version}` : "Senza versione"}</span>
                <Badge variant="outline">{game.sent ? "caricato" : "arrivato con Ariminum"}</Badge>
              </div>
              <p className="text-sm text-muted-foreground">
                {[game.commit, `del ${day(game.date)}`, megabytes(game.bytes)].filter(Boolean).join(" · ")}
              </p>
            </div>
          ) : (
            <p className="text-sm">Non c'è ancora: caricane uno.</p>
          )}
        </CardContent>
      </Card>
      <Card>
        <CardHeader>
          <CardTitle>Caricane uno più nuovo</CardTitle>
          <CardDescription>
            È lo zip <b>Ariminum-windows</b> che si scarica da GitHub: Actions, flusso «Windows». Così com'è.
          </CardDescription>
        </CardHeader>
        <CardContent className="grid gap-4">
          <Drop words="lo zip del gioco" disabled={gone !== null} onFile={(file) => void take(file)} />
          {gone !== null && (
            <Bar
              words={gone < 1 ? `Caricamento: ${Math.round(gone * 100)}%. Non chiudere la pagina.` : "Lo controllo…"}
              part={gone}
              onStop={() => sending.current?.abort()}
            />
          )}
          {told.free !== null && <p className="text-xs text-muted-foreground">Sul disco ci sono {megabytes(told.free)} liberi.</p>}
        </CardContent>
      </Card>
    </div>
  )
}
