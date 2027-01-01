// Files from the server, and how far their download is.

export interface FileName {
  name: string
  bytes: number
}

/** Counts bytes: what is still to come and what is here. */
export class Progress {
  private whole = 0
  private here = 0

  constructor(private readonly say: (part: number) => void) {}

  expect(bytes: number) {
    this.whole += bytes
  }

  arrived(bytes: number) {
    this.here += bytes
    this.say(this.whole ? Math.min(1, this.here / this.whole) : 0)
  }
}

export class Outside extends Error {}

async function ask(name: string, signal?: AbortSignal) {
  const answer = await fetch(`/dati/${name}`, { signal, credentials: "same-origin" })
  if (answer.status === 401) throw new Outside("la sessione è finita")
  if (!answer.ok) throw new Error(`${name}: il server risponde ${answer.status}`)
  return answer
}

export const address = (file: FileName) => `/dati/${file.name}`

export async function readSheet<T>(name: string): Promise<T> {
  return (await ask(name)).json() as Promise<T>
}

/** A whole file. Its length is known, so that it is written once and where it stays. */
export async function readFile(file: FileName, progress?: Progress, signal?: AbortSignal): Promise<Uint8Array> {
  const answer = await ask(file.name, signal)
  const bytes = new Uint8Array(file.bytes)
  const reader = answer.body?.getReader()
  if (!reader) return new Uint8Array(await answer.arrayBuffer())
  let at = 0
  for (;;) {
    const { done, value } = await reader.read()
    if (done) break
    if (at + value.length > bytes.length) throw new Error(`${file.name}: è più lungo di quanto dice l'indice`)
    bytes.set(value, at)
    at += value.length
    progress?.arrived(value.length)
  }
  if (at !== bytes.length) throw new Error(`${file.name}: si è interrotto`)
  return bytes
}
