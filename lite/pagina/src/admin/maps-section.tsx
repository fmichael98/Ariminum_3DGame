import { CircleAlertIcon, CircleCheckIcon, UploadIcon } from "lucide-react"
import { useCallback, useEffect, useRef, useState } from "react"
import { toast } from "sonner"
import { Ask } from "@/admin/ask"
import { useLast } from "@/admin/use-last"
import { Badge } from "@/components/ui/badge"
import { Button } from "@/components/ui/button"
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card"
import { Progress } from "@/components/ui/progress"
import { Spinner } from "@/components/ui/spinner"
import { api, day, errorText, type MapLine, type Maps, megabytes, send, type Work, when } from "@/lib/api"
import { cn } from "@/lib/utils"

/** Which map is played in, and another one in its place. */
export function MapsSection() {
  const [told, setTold] = useState<Maps | null>(null)
  const [choosing, setChoosing] = useState<MapLine | null>(null)
  /** which part has gone, while this page is sending one */
  const [gone, setGone] = useState<number | null>(null)
  const sending = useRef<AbortController | null>(null)
  const chosen = useLast(choosing)

  const load = useCallback(async () => {
    try {
      setTold(await api<Maps>("/api/admin/maps"))
    } catch (problem) {
      toast.error(errorText(problem))
    }
  }, [])
  const busy = told?.work.at === "coming" || told?.work.at === "preparing"
  useEffect(() => void load(), [load])
  useEffect(() => {
    if (!busy) return
    const again = setInterval(() => void load(), 1000)
    return () => clearInterval(again)
  }, [busy, load])

  const take = async (file: File) => {
    if (!told || sending.current) return
    if (!/\.zip$/i.test(file.name)) return void toast.error("Serve uno zip: il pacchetto della mappa")
    if (file.size > told.longest) return void toast.error(`La mappa può pesare al massimo ${megabytes(told.longest)}`)
    const stop = new AbortController()
    sending.current = stop
    setGone(0)
    try {
      await send("/api/admin/maps", file, setGone, stop.signal)
    } catch (problem) {
      toast.error(errorText(problem))
    }
    sending.current = null
    setGone(null)
    void load()
  }
  const use = async (map: MapLine) => {
    try {
      await api("/api/admin/maps/use", { name: map.name })
      toast.success("Fatto: chi entra adesso trova questa mappa")
    } catch (problem) {
      toast.error(errorText(problem))
    }
    void load()
  }
  const stop = async () => {
    if (sending.current) return sending.current.abort()
    try {
      await api("/api/admin/maps/stop", {})
    } catch (problem) {
      toast.error(errorText(problem))
    }
    void load()
  }

  if (!told) return <Spinner className="mx-auto my-16 size-6" />
  const now = told.maps.find((map) => map.using)
  const before = told.maps.find((map) => map.before && map.fits)
  const others = told.maps.filter((map) => !map.using)
  return (
    <div className="grid gap-4">
      <Card>
        <CardHeader>
          <CardTitle>Mappa in uso</CardTitle>
          <CardDescription>È quella che trova chi entra. Chi sta giocando finisce in quella che aveva.</CardDescription>
        </CardHeader>
        <CardContent className="grid gap-4">
          {now && <MapFacts map={now} large />}
          {before && !busy && (
            <div>
              <Button variant="outline" onClick={() => setChoosing(before)}>
                Rimetti quella di prima
              </Button>
            </div>
          )}
        </CardContent>
      </Card>

      <Card>
        <CardHeader>
          <CardTitle>Carica una mappa nuova</CardTitle>
          <CardDescription>
            È il pacchetto di Rimini3D, lo stesso zip del gioco per Windows: <b>rimini-mappa.zip</b>, anche dentro lo zip che si
            scarica da GitHub. Il server lo controlla e lo prepara da solo in qualche minuto; intanto si continua a giocare.
          </CardDescription>
        </CardHeader>
        <CardContent className="grid gap-4">
          <Drop disabled={busy || gone !== null} onFile={(file) => void take(file)} />
          <Going work={told.work} gone={gone} onStop={() => void stop()} />
          {told.free !== null && <p className="text-xs text-muted-foreground">Sul disco ci sono {megabytes(told.free)} liberi.</p>}
        </CardContent>
      </Card>

      {others.length > 0 && (
        <Card>
          <CardHeader>
            <CardTitle>Altre mappe</CardTitle>
            <CardDescription>Di quelle caricate si tengono quella in uso e quella di prima.</CardDescription>
          </CardHeader>
          <CardContent>
            <ul className="divide-y rounded-lg border">
              {others.map((map) => (
                <li key={map.name} className="flex flex-wrap items-center gap-3 px-4 py-3">
                  <div className="min-w-0 grow">
                    <MapFacts map={map} />
                  </div>
                  <Button size="sm" variant="outline" disabled={!map.fits || busy} onClick={() => setChoosing(map)}>
                    Usa questa
                  </Button>
                </li>
              ))}
            </ul>
          </CardContent>
        </Card>
      )}

      <Ask
        open={choosing !== null}
        onClose={() => setChoosing(null)}
        title="Cambiare mappa?"
        words={chosen ? `Si usa quella del ${day(chosen.date)} (${chosen.commit}). L'altra resta, e si può rimettere.` : ""}
        yes="Cambia"
        onYes={() => choosing && void use(choosing)}
      />
    </div>
  )
}

function MapFacts({ map, large }: { map: MapLine; large?: boolean }) {
  return (
    <div>
      <div className="flex flex-wrap items-center gap-x-2 gap-y-1">
        <span className={cn("font-medium", large && "text-lg")}>Mappa {map.commit || "senza commit"}</span>
        <Badge variant="outline">{map.sent === null ? "arrivata col gioco" : "caricata"}</Badge>
        {!map.fits && <Badge variant="outline" className="border-warn/40 text-warn">da ricaricare</Badge>}
      </div>
      <p className="text-sm text-muted-foreground">
        pacchetto del {day(map.date)} · {map.zones} zone · {megabytes(map.bytes)}
        {map.sent !== null && ` · caricata il ${when(map.sent)}`}
      </p>
      {!map.fits && (
        <p className="text-sm text-muted-foreground">È stata preparata per un'altra versione del gioco: carica di nuovo il suo zip.</p>
      )}
    </div>
  )
}

function Drop({ disabled, onFile }: { disabled: boolean; onFile: (file: File) => void }) {
  const [over, setOver] = useState(false)
  return (
    <label
      className={cn(
        "flex cursor-pointer flex-col items-center gap-2 rounded-lg border-2 border-dashed p-8 text-center text-sm text-muted-foreground transition-colors hover:border-primary/60 hover:bg-accent/40 has-focus-visible:border-ring",
        over && "border-primary bg-primary/10",
        disabled && "pointer-events-none opacity-50",
      )}
      onDragOver={(event) => {
        event.preventDefault()
        setOver(true)
      }}
      onDragLeave={() => setOver(false)}
      onDrop={(event) => {
        event.preventDefault()
        setOver(false)
        const [file] = event.dataTransfer.files
        if (file && !disabled) onFile(file)
      }}
    >
      <UploadIcon className="size-6" />
      <input
        type="file"
        accept=".zip"
        disabled={disabled}
        className="sr-only"
        onChange={(event) => {
          const file = event.target.files?.[0]
          event.target.value = ""
          if (file) onFile(file)
        }}
      />
      <span>
        Trascina qui lo zip della mappa, o <b className="text-foreground">sceglilo</b>
      </span>
    </label>
  )
}

/** What is going on with the last one that was sent. */
function Going({ work, gone, onStop }: { work: Work; gone: number | null; onStop: () => void }) {
  if (gone !== null || work.at === "coming") {
    const part = gone ?? (work.at === "coming" ? work.here / Math.max(1, work.whole) : 0)
    return <Bar words={`Caricamento: ${Math.round(part * 100)}%. Non chiudere la pagina.`} part={part} onStop={onStop} />
  }
  if (work.at === "preparing") {
    const part = work.part === null ? "" : ` (${Math.round(work.part * 100)}%)`
    return <Bar words={`${capital(work.words)}${part}. La pagina si può chiudere.`} part={work.part} onStop={onStop} />
  }
  if (work.at === "done") {
    return (
      <p className="flex gap-2 text-sm text-ok" role="status">
        <CircleCheckIcon className="mt-0.5 size-4 shrink-0" /> La mappa nuova è in uso.
      </p>
    )
  }
  if (work.at === "failed") {
    return (
      <p className="flex gap-2 text-sm text-destructive" role="alert">
        <CircleAlertIcon className="mt-0.5 size-4 shrink-0" /> Mappa non accettata: {work.words}. Si continua con quella in uso.
      </p>
    )
  }
  return null
}

const capital = (words: string) => words.charAt(0).toUpperCase() + words.slice(1)

function Bar({ words, part, onStop }: { words: string; part: number | null; onStop: () => void }) {
  return (
    <div className="grid gap-2" role="status">
      <div className="flex items-center justify-between gap-4 text-sm">
        <span>{words}</span>
        <Button size="sm" variant="ghost" onClick={onStop}>
          Annulla
        </Button>
      </div>
      <Progress value={part === null ? undefined : part * 100} className={cn(part === null && "animate-pulse")} />
    </div>
  )
}
