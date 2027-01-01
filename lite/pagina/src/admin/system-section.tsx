import { useEffect, useState } from "react"
import { toast } from "sonner"
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card"
import { Spinner } from "@/components/ui/spinner"
import { api, errorText, megabytes, type System } from "@/lib/api"

const FROM_SSH: [string, string][] = [
  ["Registro", "journalctl -u ariminum -f"],
  ["Riavvio", "sudo systemctl restart ariminum"],
  [
    "Password di admin dimenticata",
    "sudo systemctl stop ariminum && sudo -u ariminum ariminum new-password admin && sudo systemctl start ariminum",
  ],
  ["Configurazione", "/etc/ariminum/config.toml"],
]

const some = (count: number, one: string, more: string) => `${count} ${count === 1 ? one : more}`

/** "2 giorni e 3 ore", "5 ore", "12 minuti" */
function lasting(seconds: number) {
  const [days, hours, minutes] = [Math.floor(seconds / 86_400), Math.floor(seconds / 3600) % 24, Math.floor(seconds / 60) % 60]
  if (days) return `${some(days, "giorno", "giorni")} e ${some(hours, "ora", "ore")}`
  return hours ? some(hours, "ora", "ore") : some(minutes, "minuto", "minuti")
}

export function SystemSection() {
  const [told, setTold] = useState<System | null>(null)
  useEffect(() => {
    api<System>("/api/admin/system").then(setTold, (problem) => toast.error(errorText(problem)))
  }, [])
  if (!told) return <Spinner className="mx-auto my-16 size-6" />
  const facts: [string, string][] = [
    ["Versione", told.version],
    ["Acceso da", lasting(told.up)],
    ["Utenti", told.suspended ? `${told.users} (${some(told.suspended, "sospeso", "sospesi")})` : String(told.users)],
    ["Dati", told.dataDir],
    ["Spazio libero", told.free === null ? "non lo dice" : megabytes(told.free)],
  ]
  return (
    <div className="grid gap-4">
      <Card>
        <CardHeader>
          <CardTitle>Server</CardTitle>
          <CardDescription>
            Il gioco si aggiorna da SMonitor con uno zip nuovo: utenti, configurazione e mappe caricate restano.
          </CardDescription>
        </CardHeader>
        <CardContent>
          <Facts facts={facts} />
        </CardContent>
      </Card>
      <Card>
        <CardHeader>
          <CardTitle>Da SSH, in caso di bisogno</CardTitle>
        </CardHeader>
        <CardContent>
          <Facts facts={FROM_SSH} code />
        </CardContent>
      </Card>
    </div>
  )
}

function Facts({ facts, code }: { facts: [string, string][]; code?: boolean }) {
  return (
    <dl className="grid gap-x-6 gap-y-3 text-sm sm:grid-cols-[13rem_1fr]">
      {facts.map(([name, value]) => (
        <div key={name} className="contents">
          <dt className="text-muted-foreground">{name}</dt>
          <dd className="min-w-0 break-words">{code ? <code className="rounded bg-muted px-1.5 py-0.5 text-xs select-all">{value}</code> : value}</dd>
        </div>
      ))}
    </dl>
  )
}
