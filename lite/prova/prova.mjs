// La pagina guidata da un browser vero: si entra con la password, si cammina, si guida, si spara; schermate e numeri in
// OUT. Senza scheda video: i fotogrammi dicono poco, il lavoro della pagina e i byte sì.
import { mkdir, writeFile } from "node:fs/promises"
import { readdir, readFile } from "node:fs/promises"
import path from "node:path"
import { chromium } from "playwright-core"

const { URL: site, OUT, PAROLA, CHROME } = process.env
await mkdir(OUT, { recursive: true })
const browser = await chromium.launch({
  executablePath: CHROME || undefined,
  args: ["--use-gl=angle", "--use-angle=swiftshader", "--enable-unsafe-swiftshader", "--ignore-gpu-blocklist", "--enable-precise-memory-info"],
})
const context = await browser.newContext({ viewport: { width: 1280, height: 720 }, locale: "it-IT" })
const page = await context.newPage()
const numbers = { site }
const troubles = []
page.on("console", (message) => message.type() === "error" && troubles.push(message.text()))
page.on("pageerror", (error) => troubles.push(String(error)))

const shot = (name) => page.screenshot({ path: path.join(OUT, `${name}.png`), timeout: 120_000 })
const report = () => page.evaluate(() => window.ariminum.report)
const until = (test, argument, timeout = 180_000) => page.waitForFunction(test, argument, { timeout, polling: 100 })
const check = (right, words) => {
  console.log(`${right ? "ok" : "NO"}  ${words}`)
  if (!right) process.exitCode = 1
}
const far = (one, other) => Math.hypot(one[0] - other[0], one[2] - other[2])
/** Megabytes of every process of the browser: the one that draws, without a card, holds what the card would. */
const memory = async () => {
  const found = {}
  for (const name of await readdir("/proc")) {
    if (!/^\d+$/.test(name)) continue
    const line = await readFile(`/proc/${name}/cmdline`, "utf8").catch(() => "")
    if (!line.includes("chrom") && !line.includes("headless")) continue
    const kind = /--type=([\w-]+)/.exec(line)?.[1] ?? "browser"
    const held = await readFile(`/proc/${name}/smaps_rollup`, "utf8").catch(() => "")
    found[kind] = Math.round((found[kind] ?? 0) + Number(/Pss:\s+(\d+)/.exec(held)?.[1] ?? 0) / 1000)
  }
  return { ...found, tutto: Object.values(found).reduce((sum, one) => sum + one, 0) }
}
/** Bytes that came over the network since the last time. */
let bytes = 0
const session = await context.newCDPSession(page)
await session.send("Network.enable")
session.on("Network.loadingFinished", (event) => (bytes += event.encodedDataLength))

try {
  // ---- la porta
  await page.goto(site)
  check(page.url().endsWith("/accesso"), "senza password si arriva alla porta")
  await shot("01-accesso")
  await page.fill("#nome", "admin")
  await page.fill("#password", "sbagliata-di-sicuro")
  await page.click("button")
  check(await page.getByText("Nome o password sbagliati").isVisible(), "una password sbagliata non entra")
  const closed = await page.request.get(`${site}/dati/citta.json`)
  check(closed.status() === 401, "i dati senza password non si scaricano")
  troubles.length = 0
  await page.fill("#nome", "admin")
  await page.fill("#password", PAROLA)
  await page.click("button")

  // ---- dal primo byte a quando si cammina
  await page.goto(`${site}/?prova`)
  bytes = 0
  const began = Date.now()
  await page.reload()
  await page.getByRole("button", { name: "Gioca" }).waitFor({ timeout: 120_000 })
  numbers.menu_secondi = (Date.now() - began) / 1000
  await shot("02-menu")
  await page.getByRole("button", { name: "Gioca" }).click()
  await until(() => ["playing", "failed"].includes(window.ariminum.report.phase.at))
  const ready = await report()
  check(ready.phase.at === "playing", `si gioca ${ready.phase.words ?? ""}`)
  numbers.pronti_secondi = ready.ready
  numbers.pronti_megabyte = bytes / 1e6
  await page.evaluate(() => window.ariminum.choose({ numbers: true }))
  // tutto ciò che serve intorno: zone, immagini, la città da lontano
  const settled = () => {
    const { city } = window.ariminum.report
    return city.here >= city.near && city.near > 0 && city.pictures === 0
  }
  await until(settled)
  await page.waitForTimeout(6000)
  numbers.intorno_megabyte = bytes / 1e6
  await shot("03-a-piedi")

  // ---- a piedi
  const before = (await report()).shown.eyes.at
  await page.keyboard.down("KeyW")
  await page.waitForTimeout(6000)
  await page.keyboard.up("KeyW")
  const walked = await report()
  check(far(before, walked.shown.eyes.at) > 1, `si cammina: ${far(before, walked.shown.eyes.at).toFixed(1)} m`)
  numbers.a_piedi = { ...walked.measures, ...walked.city }
  numbers.memoria_a_piedi = await memory()
  await shot("04-piu-avanti")

  // in volo
  await page.keyboard.press("KeyV")
  await until(() => window.ariminum.report.shown.me.flying)
  await page.keyboard.down("Space")
  await until((low) => window.ariminum.report.shown.eyes.at[1] > low + 45, before[1]).catch(() => troubles.push("non è salito"))
  await page.keyboard.up("Space")
  await until(settled)
  await page.waitForTimeout(2500)
  await shot("05-in-volo")
  numbers.in_volo = (await report()).measures
  await page.keyboard.press("KeyM")
  await page.waitForTimeout(1500)
  await shot("06-mappa")
  await page.keyboard.press("KeyM")
  await page.keyboard.press("KeyP")
  await page.getByText("In pausa").waitFor()
  await shot("07-pausa")
  await page.getByRole("button", { name: "Torna al menu" }).click()

  // ---- in auto
  await page.getByRole("radio", { name: /Guida libera/ }).click()
  await page.getByRole("button", { name: "Gioca" }).click()
  await until(() => window.ariminum.report.shown?.car)
  await until(settled)
  await page.waitForTimeout(2500)
  await shot("08-auto-ferma")
  const parked = (await report()).shown.car.at
  await page.keyboard.down("KeyW")
  await until(() => window.ariminum.report.shown.car.speed > 9).catch(() => troubles.push("l'auto non arriva a 30 all'ora"))
  await shot("09-auto-va")
  await page.keyboard.down("KeyA")
  await page.waitForTimeout(1500)
  await shot("10-auto-sterza")
  await page.keyboard.up("KeyA")
  await page.keyboard.up("KeyW")
  const driven = await report()
  check(far(parked, driven.shown.car.at) > 5, `si guida: ${far(parked, driven.shown.car.at).toFixed(1)} m, ${(driven.shown.car.speed * 3.6).toFixed(0)} km/h`)
  numbers.in_auto = { ...driven.measures, ...driven.city }
  numbers.memoria_in_auto = await memory()
  await page.keyboard.press("KeyP")
  await page.getByRole("button", { name: "Torna al menu" }).click()

  // ---- contro le sagome
  await page.getByRole("radio", { name: /Bersagli/ }).click()
  await page.getByRole("button", { name: "Gioca" }).click()
  await until(() => window.ariminum.report.shown?.range)
  await until(settled)
  const rounds = (await report()).shown.hand.rounds
  await page.mouse.click(640, 360)
  await page.waitForTimeout(1000)
  await page.mouse.down()
  await page.waitForTimeout(1500)
  await shot("11-bersagli")
  await page.mouse.up()
  const left = (await report()).shown.hand.rounds
  check(left < rounds, `si spara: ${rounds - left} colpi`)
  numbers.bersagli = (await report()).measures

  const credits = async () => {
    await page.keyboard.press("KeyP")
    await page.getByRole("button", { name: "Torna al menu" }).click()
    await page.getByText("Crediti e licenza").click()
    await page.waitForTimeout(500)
    await shot("12-crediti")
  }
  await credits()
  check(troubles.length === 0, `nessun errore nella pagina ${troubles.slice(0, 5).join(" | ")}`)
} catch (problem) {
  console.log(`NO  la prova si è fermata: ${problem}`)
  console.log(troubles.join("\n"))
  process.exitCode = 1
  await shot("99-dove-si-e-fermata").catch(() => undefined)
  numbers.fermata = await report().catch(() => undefined)
} finally {
  await writeFile(path.join(OUT, "numeri.json"), JSON.stringify(numbers, null, 2))
  await browser.close()
}
