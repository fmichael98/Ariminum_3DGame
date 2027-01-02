// Questions to the server, for the panel and the menu.

/** The server wants it on whatever changes something (crates/server/src/site.rs). */
const OURS = { "X-Ariminum": "1" }

export const errorText = (problem: unknown) => (problem instanceof Error ? problem.message : String(problem))

const outside = () => {
  location.assign("/accesso")
  return new Error("la sessione è finita")
}

/** Asks, or changes something if there is a body. An error carries the words of the server. */
export async function api<T>(path: string, body?: unknown): Promise<T> {
  let answer: Response
  try {
    answer = await fetch(path, {
      method: body === undefined ? "GET" : "POST",
      headers: body === undefined ? undefined : OURS,
      body: body === undefined ? undefined : JSON.stringify(body),
      credentials: "same-origin",
      cache: "no-store",
    })
  } catch {
    throw new Error("il server non risponde")
  }
  if (answer.status === 401) throw outside()
  const told = (await answer.json().catch(() => null)) as (T & { error?: string }) | null
  if (!answer.ok || !told) throw new Error(told?.error ?? `il server risponde ${answer.status}`)
  return told
}

/** Sends a file as it is, and says which part of it has gone. */
export function send(path: string, file: File, gone: (part: number) => void, stop: AbortSignal): Promise<void> {
  return new Promise((resolve, reject) => {
    const sender = new XMLHttpRequest()
    sender.open("POST", path)
    sender.setRequestHeader("X-Ariminum", "1")
    sender.setRequestHeader("Content-Type", "application/zip")
    sender.upload.onprogress = (event) => gone(event.loaded / Math.max(1, event.total))
    sender.onload = () => {
      if (sender.status === 401) return reject(outside())
      if (sender.status < 300) return resolve()
      let words = `il server risponde ${sender.status}`
      try {
        words = (JSON.parse(sender.responseText) as { error?: string }).error ?? words
      } catch {
        // an answer without words
      }
      reject(new Error(words))
    }
    sender.onerror = () => reject(new Error("il caricamento si è interrotto"))
    sender.onabort = () => reject(new Error("caricamento annullato"))
    stop.addEventListener("abort", () => sender.abort())
    sender.send(file)
  })
}

export interface Me {
  name: string
  admin: boolean
  version: string
}

export interface UserLine {
  name: string
  admin: boolean
  you: boolean
  suspended: boolean
  mustChoose: boolean
  lastIn: number | null
}

export interface MapLine {
  name: string
  using: boolean
  before: boolean
  /** it was prepared for this version of the game */
  fits: boolean
  commit: string
  date: string
  zones: number
  bytes: number
  /** bytes of the package it was prepared from, if it is here to be downloaded */
  original: number | null
  /** when it was sent; null is the one that came with the game */
  sent: number | null
}

export type Work =
  | { at: "idle" }
  | { at: "coming"; here: number; whole: number }
  | { at: "preparing"; words: string; part: number | null }
  | { at: "done" | "failed"; words: string }

export interface Maps {
  maps: MapLine[]
  work: Work
  free: number | null
  longest: number
}

/** The game for Windows. */
export interface WindowsGame {
  address: string
  version: string
  commit: string
  date: string
  bytes: number
  sent: boolean
}

/** What can be taken home. */
export interface Downloads {
  game: WindowsGame | null
  /** the map in use; without bytes, its original is not here */
  map: { address: string; commit: string; date: string; bytes: number | null } | null
  /** whether that game reads that map */
  opens: boolean
}

export interface System {
  version: string
  up: number
  users: number
  suspended: number
  dataDir: string
  free: number | null
}

export const megabytes = (bytes: number) => `${Math.round(bytes / 1e6).toLocaleString("it-IT")} MB`

/** "2 gen 2027, 14:05" */
export const when = (seconds: number) =>
  new Date(seconds * 1000).toLocaleString("it-IT", { day: "numeric", month: "short", year: "numeric", hour: "2-digit", minute: "2-digit" })

/** The day of a package, "2027-01-02" or with the hour after it, as one says it. */
export const day = (date: string) => {
  const at = new Date(`${date.slice(0, 10)}T12:00:00`)
  return Number.isNaN(at.getTime()) ? date : at.toLocaleDateString("it-IT", { day: "numeric", month: "long", year: "numeric" })
}
