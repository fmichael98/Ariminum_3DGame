import { BanIcon, CopyIcon, EllipsisVerticalIcon, KeyRoundIcon, PlusIcon, Trash2Icon, UserCheckIcon } from "lucide-react"
import { type FormEvent, useCallback, useEffect, useState } from "react"
import { toast } from "sonner"
import { Ask } from "@/admin/ask"
import { useLast } from "@/admin/use-last"
import { Badge } from "@/components/ui/badge"
import { Button } from "@/components/ui/button"
import { Card, CardAction, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card"
import { Dialog, DialogContent, DialogDescription, DialogFooter, DialogHeader, DialogTitle } from "@/components/ui/dialog"
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu"
import { Input } from "@/components/ui/input"
import { Spinner } from "@/components/ui/spinner"
import { Switch } from "@/components/ui/switch"
import { api, errorText, type UserLine, when } from "@/lib/api"
import { cn } from "@/lib/utils"

interface Given {
  name: string
  password: string
}

/** Who can come in: new users, another password, suspend, remove. */
export function UsersSection() {
  const [users, setUsers] = useState<UserLine[] | null>(null)
  const [adding, setAdding] = useState(false)
  const [removing, setRemoving] = useState<UserLine | null>(null)
  const [resetting, setResetting] = useState<UserLine | null>(null)
  const [given, setGiven] = useState<Given | null>(null)

  const [resettingName, removingName] = [useLast(resetting)?.name, useLast(removing)?.name]

  const load = useCallback(() => {
    api<{ users: UserLine[] }>("/api/admin/users").then(
      (told) => setUsers(told.users),
      (problem) => toast.error(errorText(problem)),
    )
  }, [])
  useEffect(load, [load])

  const change = async (path: string, body: unknown, done: string) => {
    try {
      await api(path, body)
      toast.success(done)
    } catch (problem) {
      toast.error(errorText(problem))
    }
    load()
  }
  const reset = async (name: string) => {
    try {
      setGiven(await api<Given>("/api/admin/users/password", { name }))
    } catch (problem) {
      toast.error(errorText(problem))
    }
    load()
  }

  if (!users) return <Spinner className="mx-auto my-16 size-6" />
  return (
    <>
      <Card>
        <CardHeader>
          <CardTitle>Utenti</CardTitle>
          <CardDescription>Ognuno entra col suo nome. Chi amministra gioca anche, e vede questo pannello.</CardDescription>
          <CardAction>
            <Button size="sm" onClick={() => setAdding(true)}>
              <PlusIcon /> Nuovo utente
            </Button>
          </CardAction>
        </CardHeader>
        <CardContent>
          <ul className="divide-y rounded-lg border">
            {users.map((user) => (
              <li key={user.name} className="flex items-center gap-3 px-4 py-3">
                <div className={cn("min-w-0 grow", user.suspended && "opacity-55")}>
                  <div className="flex flex-wrap items-center gap-x-2 gap-y-1">
                    <span className="font-medium">{user.name}</span>
                    {user.admin && <Badge variant="outline" className="border-warn/40 text-warn">amministra</Badge>}
                    {user.you && <Badge variant="outline">tu</Badge>}
                    {user.suspended && <Badge variant="outline">sospeso</Badge>}
                    {user.mustChoose && <Badge variant="outline">deve scegliere la password</Badge>}
                  </div>
                  <p className="text-xs text-muted-foreground">
                    {user.lastIn ? `ultimo accesso ${when(user.lastIn)}` : "non è mai entrato"}
                  </p>
                </div>
                {user.you ? (
                  <Button variant="ghost" size="sm" asChild>
                    <a href="/parola">
                      <KeyRoundIcon /> Cambia password
                    </a>
                  </Button>
                ) : (
                  <DropdownMenu>
                    <DropdownMenuTrigger asChild>
                      <Button variant="ghost" size="icon-sm" aria-label={`Gestisci ${user.name}`}>
                        <EllipsisVerticalIcon />
                      </Button>
                    </DropdownMenuTrigger>
                    <DropdownMenuContent align="end" className="w-56">
                      <DropdownMenuItem onSelect={() => setResetting(user)}>
                        <KeyRoundIcon /> Nuova password
                      </DropdownMenuItem>
                      <DropdownMenuItem
                        onSelect={() =>
                          void change(
                            "/api/admin/users/suspended",
                            { name: user.name, suspended: !user.suspended },
                            user.suspended ? `${user.name} può di nuovo entrare` : `${user.name} non può più entrare`,
                          )
                        }
                      >
                        {user.suspended ? <UserCheckIcon /> : <BanIcon />}
                        {user.suspended ? "Fai rientrare" : "Sospendi"}
                      </DropdownMenuItem>
                      <DropdownMenuSeparator />
                      <DropdownMenuItem variant="destructive" onSelect={() => setRemoving(user)}>
                        <Trash2Icon /> Togli
                      </DropdownMenuItem>
                    </DropdownMenuContent>
                  </DropdownMenu>
                )}
              </li>
            ))}
          </ul>
        </CardContent>
      </Card>

      <NewUser
        open={adding}
        onClose={() => setAdding(false)}
        onMade={(made) => {
          setAdding(false)
          setGiven(made)
          load()
        }}
      />
      <Ask
        open={resetting !== null}
        onClose={() => setResetting(null)}
        title={`Nuova password per ${resettingName}?`}
        words="Quella di adesso smette di valere, e chi è dentro con quella esce."
        yes="Dagliene una nuova"
        onYes={() => resetting && void reset(resetting.name)}
      />
      <Ask
        open={removing !== null}
        onClose={() => setRemoving(null)}
        title={`Togliere ${removingName}?`}
        words="Non si torna indietro. Per non farlo entrare per un po', sospendilo."
        yes="Togli"
        destructive
        onYes={() => removing && void change("/api/admin/users/remove", { name: removing.name }, `${removing.name} non c'è più`)}
      />
      <GivenPassword given={given} onClose={() => setGiven(null)} />
    </>
  )
}

function NewUser({ open, onClose, onMade }: { open: boolean; onClose: () => void; onMade: (given: Given) => void }) {
  const [name, setName] = useState("")
  const [admin, setAdmin] = useState(false)
  const [problem, setProblem] = useState("")
  const [busy, setBusy] = useState(false)
  useEffect(() => {
    if (!open) return
    setName("")
    setAdmin(false)
    setProblem("")
  }, [open])

  const save = async (event: FormEvent) => {
    event.preventDefault()
    setBusy(true)
    try {
      onMade(await api<Given>("/api/admin/users", { name, admin }))
    } catch (trouble) {
      setProblem(errorText(trouble))
    }
    setBusy(false)
  }
  return (
    <Dialog open={open} onOpenChange={(open) => !open && onClose()}>
      <DialogContent className="sm:max-w-md">
        <form onSubmit={(event) => void save(event)} className="grid gap-5">
          <DialogHeader>
            <DialogTitle>Nuovo utente</DialogTitle>
            <DialogDescription>La prima password la inventa il server: gliela dai tu, e al primo accesso ne sceglie una sua.</DialogDescription>
          </DialogHeader>
          <div className="space-y-2">
            <label htmlFor="new-name" className="text-sm font-medium">
              Nome utente
            </label>
            <Input
              id="new-name"
              value={name}
              onChange={(event) => setName(event.target.value)}
              autoCapitalize="none"
              autoComplete="off"
              spellCheck={false}
              aria-invalid={problem !== ""}
              required
            />
            <p className={cn("text-xs text-muted-foreground", problem && "text-destructive")} role={problem ? "alert" : undefined}>
              {problem || "Da 2 a 32 caratteri: lettere, cifre, punto, trattino e _."}
            </p>
          </div>
          <label className="flex items-center gap-3 text-sm">
            <Switch checked={admin} onCheckedChange={setAdmin} />
            Amministra anche lui (utenti e mappa)
          </label>
          <DialogFooter>
            <Button type="button" variant="outline" onClick={onClose}>
              Annulla
            </Button>
            <Button type="submit" disabled={busy || name.trim().length < 2}>
              {busy && <Spinner />} Crea
            </Button>
          </DialogFooter>
        </form>
      </DialogContent>
    </Dialog>
  )
}

/** The password to hand over: it is seen only here and only now. */
function GivenPassword({ given: now, onClose }: { given: Given | null; onClose: () => void }) {
  const given = useLast(now)
  const copy = () => {
    // without HTTPS a browser may not let us: the password is there to be read
    navigator.clipboard?.writeText(given?.password ?? "").then(
      () => toast.success("Copiata"),
      () => toast.error("Il browser non la lascia copiare: trascrivila"),
    ) ?? toast.error("Il browser non la lascia copiare: trascrivila")
  }
  return (
    <Dialog open={now !== null} onOpenChange={(open) => !open && onClose()}>
      <DialogContent className="sm:max-w-md">
        <DialogHeader>
          <DialogTitle>Password provvisoria di {given?.name}</DialogTitle>
          <DialogDescription>Dagliela adesso: chiusa questa finestra non si vede più. Al primo accesso ne sceglie una sua.</DialogDescription>
        </DialogHeader>
        <div className="flex items-center gap-2">
          <code data-testid="given" className="grow rounded-lg bg-muted px-4 py-3 text-center text-lg tracking-wide select-all">
            {given?.password}
          </code>
          <Button variant="outline" size="icon" aria-label="Copia" onClick={copy}>
            <CopyIcon />
          </Button>
        </div>
        <DialogFooter>
          <Button onClick={onClose}>Fatto</Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  )
}
