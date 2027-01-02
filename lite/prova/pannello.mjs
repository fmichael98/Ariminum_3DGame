// Il pannello, con un browser vero: admin crea un utente, che sceglie la sua password e gioca; intanto admin carica
// una mappa rovinata (rifiutata), una vera, e torna a quella di prima. Chi gioca non se ne accorge.
import { execFileSync } from "node:child_process"
import { createHash } from "node:crypto"
import { readFile, writeFile } from "node:fs/promises"
import path from "node:path"
import { chromium } from "playwright-core"

const { URL: site, OUT, PAROLA, CHROME } = process.env
const browser = await chromium.launch({
  executablePath: CHROME || undefined,
  args: ["--use-gl=angle", "--use-angle=swiftshader", "--enable-unsafe-swiftshader", "--ignore-gpu-blocklist"],
})
const numbers = {}
const troubles = []
const check = (right, words) => {
  console.log(`${right ? "ok" : "NO"}  ${words}`)
  if (!right) process.exitCode = 1
}
/** Somebody with a browser of their own. */
const somebody = async () => {
  const context = await browser.newContext({ viewport: { width: 1100, height: 760 }, locale: "it-IT" })
  const page = await context.newPage()
  page.on("pageerror", (error) => troubles.push(String(error)))
  return page
}
const shot = (page, name) => page.screenshot({ path: path.join(OUT, `${name}.png`), timeout: 120_000 })
const enter = async (page, name, password) => {
  await page.goto(`${site}/accesso`)
  await page.fill("#nome", name)
  await page.fill("#password", password)
  await page.click("button")
}
const told = (page, address) => page.evaluate((address) => fetch(address).then((answer) => answer.json()), address)
const status = (page, address, body) =>
  page.evaluate(
    ([address, body]) =>
      fetch(address, body ? { method: "POST", headers: { "X-Ariminum": "1" }, body } : {}).then((answer) => answer.status),
    [address, body],
  )

const admin = await somebody()
const luisa = await somebody()
try {
  // ---- utenti
  await enter(admin, "admin", PAROLA)
  await admin.goto(site)
  await admin.getByRole("link", { name: "Pannello" }).click()
  await admin.getByText("Ognuno entra col suo nome").waitFor()
  await admin.getByRole("button", { name: "Nuovo utente" }).click()
  await admin.fill("#new-name", "Luisa")
  await admin.getByRole("button", { name: "Crea" }).click()
  const given = await admin.getByTestId("given").innerText()
  check(/^\w{4}-\w{4}-\w{4}$/.test(given), "admin crea un utente e ne vede la password provvisoria")
  await shot(admin, "29-password-provvisoria")
  await admin.getByRole("button", { name: "Fatto" }).click()
  await admin.getByRole("dialog").waitFor({ state: "detached" })
  await shot(admin, "30-pannello-utenti")

  await enter(luisa, "luisa", given)
  check(luisa.url().endsWith("/parola"), "al primo accesso si sceglie la password")
  await shot(luisa, "31-scegli-la-password")
  await luisa.goto(site)
  check(luisa.url().endsWith("/parola"), "e prima non si va da nessuna parte")
  const own = `scelta-${Date.now()}`
  await luisa.fill("#attuale", given)
  await luisa.fill("#nuova", own)
  await luisa.fill("#ancora", own)
  await luisa.click("button")
  await luisa.getByRole("button", { name: "Gioca" }).waitFor({ timeout: 60_000 })
  check((await luisa.getByRole("link", { name: "Pannello" }).count()) === 0, "chi gioca non vede il pannello")
  await luisa.goto(`${site}/admin`)
  check(!luisa.url().includes("admin"), "né ci arriva scrivendo l'indirizzo")
  check((await status(luisa, "/api/admin/users")) === 403, "né lo può chiedere al server")
  check((await status(luisa, "/api/admin/users/remove", '{"name":"admin"}')) === 403, "né può togliere admin")

  // ---- luisa gioca, e continua mentre la mappa cambia
  await luisa.goto(`${site}/?prova`)
  await luisa.getByRole("button", { name: "Gioca" }).click()
  await luisa.waitForFunction(() => window.ariminum.report.phase.at === "playing", null, { timeout: 120_000 })
  const before = await luisa.evaluate(() => window.ariminum.state.index.commit)

  // ---- mappe
  await admin.getByRole("tab", { name: "Mappa" }).click()
  await admin.getByText("Mappa in uso").waitFor()
  await shot(admin, "32-pannello-mappa")
  const send = (file) => admin.setInputFiles("input[type=file]", path.resolve(file))
  const alert = admin.getByRole("alert")
  await send("altro.zip")
  await alert.getByText("non è il pacchetto della mappa").waitFor({ timeout: 60_000 })
  check(true, "uno zip d'altro si rifiuta, e si dice perché")
  await send("rovinata.zip")
  await alert.getByText(/rovinato|strano|non si legge/).waitFor({ timeout: 300_000 })
  await shot(admin, "33-mappa-rovinata")
  const still = await told(admin, "/api/admin/maps")
  check(still.maps.length === 1 && still.maps[0].using, "una mappa rovinata si rifiuta, e resta quella di prima")

  const began = Date.now()
  await send("da-github.zip")
  await admin.getByText(/Preparo le zone \(\d+%\)/).waitFor({ timeout: 300_000 })
  await shot(admin, "34-mappa-in-preparazione")
  let peak = 0
  for (;;) {
    const { work } = await told(admin, "/api/admin/maps")
    if (work.at === "done" || work.at === "failed") {
      check(work.at === "done", `la mappa vera si prepara: ${work.words}`)
      numbers.preparazione = work.words
      break
    }
    const held = execFileSync("sh", ["-c", "ps -C cuoci -o rss=,ni= || true"]).toString().trim().split(/\s+/)
    peak = Math.max(peak, Number(held[0] || 0) / 1000)
    if (held[1]) numbers.priorita = Number(held[1])
    await new Promise((later) => setTimeout(later, 400))
  }
  numbers.dal_pannello_secondi = (Date.now() - began) / 1000
  numbers.memoria_cuoci_megabyte = Math.round(peak)
  await admin.getByText("La mappa nuova è in uso").waitFor()
  await shot(admin, "35-mappa-nuova-in-uso")
  const now = (await told(admin, "/api/admin/maps")).maps
  numbers.mappe = now.map(({ commit, date, zones, bytes, using }) => ({ commit, date, zones, bytes, using }))
  check(now[0].using && now[0].commit !== before, `in uso la ${now[0].commit}, prima la ${before}`)

  // chi stava giocando va avanti con la sua: una zona che non aveva ancora si scarica ancora
  const goes = await luisa.evaluate(async () => {
    const { ariminum } = window
    const far = ariminum.city.parts.find((part) => !part.solid)
    const answer = await fetch(`/dati/${far.sheet.file.name}`)
    return { phase: ariminum.report.phase.at, problem: ariminum.report.city.problem, zone: answer.status }
  })
  check(goes.phase === "playing" && !goes.problem && goes.zone === 200, "chi stava giocando continua nella mappa che aveva")
  // torna al menu: senza scheda video due pagine che disegnano insieme si tolgono il tempo, e la seconda non risponde
  await luisa.evaluate(() => window.ariminum.leave())

  // chi entra adesso trova la nuova, coi suoi crediti
  const open = () => admin.waitForFunction(() => window.ariminum?.report.phase.at === "menu", null, { timeout: 60_000 })
  await admin.goto(`${site}/?prova`)
  await open()
  await admin.getByText("Crediti e licenza").click()
  await admin.getByText(`Commit ${now[0].commit}`).waitFor()
  check(await admin.locator("pre", { hasText: "OpenStreetMap" }).isVisible(), "i crediti sono quelli della mappa nuova")
  await shot(admin, "36-crediti-mappa-nuova")
  await admin.keyboard.press("Escape")
  await admin.evaluate(() => window.ariminum.choose({ numbers: true }))
  await admin.getByRole("button", { name: "Gioca" }).click()
  await admin.waitForFunction(
    () => {
      const { phase, city } = window.ariminum.report
      return phase.at === "playing" && city.near > 0 && city.here >= city.near && city.pictures === 0
    },
    null,
    { timeout: 240_000 },
  )
  await admin.waitForTimeout(5000)
  await shot(admin, "37-si-gioca-nella-nuova")
  numbers.mappa_nuova = await admin.evaluate(() => ({ ...window.ariminum.report.measures, ...window.ariminum.report.city }))

  // ---- a casa: il gioco e la mappa appena caricata, come la si era mandata
  await admin.goto(site)
  await admin.getByRole("button", { name: "Scarica per Windows" }).click()
  const saved = async (name) => {
    const coming = admin.waitForEvent("download", { timeout: 120_000 })
    await admin.getByRole("link", { name: /Scarica, \d+ MB/ }).nth(name === "mappa" ? 1 : 0).click()
    const file = await coming
    return { name: file.suggestedFilename(), print: createHash("sha256").update(await readFile(await file.path())).digest("hex") }
  }
  const print = async (file) => createHash("sha256").update(await readFile(file)).digest("hex")
  await admin.getByRole("link", { name: /Scarica, \d+ MB/ }).nth(1).waitFor()
  await admin.waitForTimeout(700)
  await shot(admin, "41-scarica-per-windows")
  const game = await saved("gioco")
  check(game.print === (await print("Ariminum-windows.zip")), `il gioco si scarica intero: ${game.name}`)
  const map = await saved("mappa")
  execFileSync("unzip", ["-q", "-o", "da-github.zip", "rimini-mappa.zip", "-d", "dentro"])
  check(map.print === (await print("dentro/rimini-mappa.zip")), `la mappa è il pacchetto originale, tolto dallo zip di GitHub: ${map.name}`)

  // ---- un gioco più nuovo dal pannello; uno più vecchio, o altro, no
  await admin.goto(`${site}/admin#windows`)
  await admin.getByText("Il gioco per Windows").first().waitFor()
  await shot(admin, "42-pannello-windows")
  await send("altro.zip")
  await admin.getByText("non è il gioco per Windows").waitFor({ timeout: 60_000 })
  await send("gioco-nuovo.zip")
  await admin.getByText("Versione 9.9.9").waitFor({ timeout: 120_000 })
  check(true, "un gioco più nuovo si carica dal pannello, e vale lui")
  await shot(admin, "43-gioco-piu-nuovo")
  await admin.goto(site)
  await admin.getByRole("button", { name: "Scarica per Windows" }).click()
  await admin.getByText("Questo gioco non apre questa mappa").waitFor()
  check(true, "se gioco e mappa non vanno d'accordo, si dice")
  await admin.waitForTimeout(700)
  await shot(admin, "44-non-vanno-d-accordo")

  // ---- e si torna indietro, poi di nuovo avanti
  await admin.goto(`${site}/admin#mappa`)
  await admin.getByRole("button", { name: "Rimetti quella di prima" }).click()
  await admin.getByRole("button", { name: "Cambia" }).click()
  await admin.getByText("Fatto: chi entra adesso").waitFor()
  const back = (await told(admin, "/api/admin/maps")).maps.find((map) => map.using)
  check(back.commit === before, "un tasto rimette la mappa di prima")
  await shot(admin, "38-rimessa-quella-di-prima")
  check((await status(admin, "/api/admin/maps/use", JSON.stringify({ name: now[0].name }))) === 200, "e si torna alla nuova")

  // ---- sospeso vuol dire fuori, subito
  await admin.getByRole("tab", { name: "Utenti" }).click()
  await admin.getByRole("button", { name: "Gestisci luisa" }).click()
  await admin.getByRole("menuitem", { name: "Sospendi" }).click()
  await admin.getByText("luisa non può più entrare").waitFor()
  check((await status(luisa, "/api/me")) === 401, "chi è sospeso è fuori subito")
  await shot(admin, "39-utente-sospeso")
  await admin.getByRole("tab", { name: "Sistema" }).click()
  await admin.getByText("Da SSH").waitFor()
  await shot(admin, "40-pannello-sistema")
  check(troubles.length === 0, `nessun errore nelle pagine ${troubles.slice(0, 5).join(" | ")}`)
} catch (problem) {
  console.log(`NO  la prova si è fermata: ${problem}`)
  console.log(troubles.join("\n"))
  process.exitCode = 1
  await shot(admin, "99-admin").catch(() => undefined)
  await shot(luisa, "99-luisa").catch(() => undefined)
} finally {
  await writeFile(path.join(OUT, "numeri-pannello.json"), JSON.stringify(numbers, null, 2))
  await browser.close()
}
