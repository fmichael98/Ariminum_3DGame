import { DownloadIcon, MapIcon, PlayIcon, ServerCogIcon, UsersIcon } from "lucide-react"
import { useEffect, useState } from "react"
import { MapsSection } from "@/admin/maps-section"
import { SystemSection } from "@/admin/system-section"
import { UsersSection } from "@/admin/users-section"
import { WindowsSection } from "@/admin/windows-section"
import { Badge } from "@/components/ui/badge"
import { Button } from "@/components/ui/button"
import { Spinner } from "@/components/ui/spinner"
import { Tabs, TabsContent, TabsList, TabsTrigger } from "@/components/ui/tabs"
import { api, errorText, type Me } from "@/lib/api"

const SECTIONS = [
  { key: "utenti", name: "Utenti", icon: UsersIcon, section: UsersSection },
  { key: "mappa", name: "Mappa", icon: MapIcon, section: MapsSection },
  { key: "windows", name: "Windows", icon: DownloadIcon, section: WindowsSection },
  { key: "sistema", name: "Sistema", icon: ServerCogIcon, section: SystemSection },
] as const

const fromAddress = () => {
  const key = location.hash.slice(1)
  return SECTIONS.find((one) => one.key === key)?.key ?? "utenti"
}

/** The panel of who looks after the server: users, map, system. */
export function Panel() {
  const [me, setMe] = useState<Me | null>(null)
  const [failed, setFailed] = useState("")
  const [section, setSection] = useState<string>(fromAddress)

  useEffect(() => {
    api<Me>("/api/me").then(setMe, (problem) => setFailed(errorText(problem)))
    const moved = () => setSection(fromAddress())
    window.addEventListener("hashchange", moved)
    return () => window.removeEventListener("hashchange", moved)
  }, [])

  if (!me) {
    return (
      <div className="grid min-h-svh place-items-center p-6 text-sm text-muted-foreground">
        {failed || <Spinner className="size-6" />}
      </div>
    )
  }
  return (
    <Tabs
      value={section}
      onValueChange={(key) => {
        history.replaceState(null, "", `#${key}`)
        setSection(key)
      }}
      className="gap-0"
    >
      <header className="sticky top-0 z-30 border-b bg-background/95 backdrop-blur">
        <div className="mx-auto flex max-w-4xl flex-wrap items-center gap-x-3 px-4 py-2">
          <h1 className="text-lg font-semibold tracking-tight">Ariminum</h1>
          <Badge variant="outline" className="border-primary/40 text-primary">
            pannello
          </Badge>
          <div className="grow" />
          <span className="text-sm text-muted-foreground">{me.name}</span>
          <Button size="sm" variant="outline" asChild>
            <a href="/">
              <PlayIcon /> Gioca
            </a>
          </Button>
          <TabsList variant="line" className="h-11 w-full justify-start rounded-none">
            {SECTIONS.map(({ key, name, icon: Icon }) => (
              <TabsTrigger
                key={key}
                value={key}
                className="flex-none gap-2 px-3 data-[state=active]:text-primary data-[state=active]:after:bg-primary"
              >
                <Icon /> {name}
              </TabsTrigger>
            ))}
          </TabsList>
        </div>
      </header>
      <main className="mx-auto w-full max-w-4xl px-4 py-6">
        {SECTIONS.map(({ key, section: Section }) => (
          <TabsContent key={key} value={key}>
            <Section />
          </TabsContent>
        ))}
      </main>
    </Tabs>
  )
}
