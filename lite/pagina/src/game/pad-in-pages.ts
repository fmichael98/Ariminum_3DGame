// The menu and the pause with a pad: cross or stick go from a button to the next, A presses it, left and right move a
// slider. It presses the same keys a person would, so that every page works without knowing of it.

import { PAD, padsHere } from "@/game/controls"

const FLICK = 0.6
const REACHED = "button, a[href], [role=slider], [role=switch], [role=radio], [role=combobox]"

const press = (key: string) => {
  const to = document.activeElement ?? document.body
  to.dispatchEvent(new KeyboardEvent("keydown", { key, code: key, bubbles: true, cancelable: true }))
}

/** What can be pressed in the page that is on top. */
const here = () => {
  const dialogs = document.querySelectorAll<HTMLElement>("[role=dialog]")
  const page = dialogs[dialogs.length - 1] ?? document
  return [...page.querySelectorAll<HTMLElement>(REACHED)].filter(
    (one) => !one.hasAttribute("disabled") && one.offsetParent !== null && !one.closest("[aria-hidden=true]"),
  )
}

const go = (by: number) => {
  const all = here()
  const now = all.indexOf(document.activeElement as HTMLElement)
  // from nowhere, the first
  all[now < 0 ? 0 : (now + by + all.length) % all.length]?.focus()
}

export class PadInPages {
  private held = new Set<string>()
  /** the page was there a moment ago: the button that opened it is not pressed in it */
  private there = false

  /** `says` tells whether that button has already done something. */
  constructor(private readonly says: (button: "back" | "start") => boolean) {
    setInterval(() => this.look(), 50)
  }

  private look() {
    const now = new Set<string>()
    for (const pad of padsHere()) {
      const has = (button: number) => pad.buttons[button]?.pressed
      const [x, y] = pad.axes
      if (has(PAD.up) || y < -FLICK) now.add("up")
      if (has(PAD.down) || y > FLICK) now.add("down")
      if (has(PAD.left) || x < -FLICK) now.add("left")
      if (has(PAD.right) || x > FLICK) now.add("right")
      if (has(PAD.a)) now.add("a")
      if (has(PAD.b)) now.add("b")
      if (has(PAD.start)) now.add("start")
    }
    const fresh = (one: string) => now.has(one) && !this.held.has(one)
    const pressed = ["up", "down", "left", "right", "a", "b", "start"].filter(fresh)
    this.held = now
    // while one plays there is no page: only what is written over the city
    const there = document.querySelector("[data-page]") !== null
    if (there && this.there) for (const one of pressed) this.does(one)
    this.there = there
  }

  private does(one: string) {
    const active = document.activeElement
    const inList = active?.closest("[role=listbox]")
    if (one === "a") return inList ? press("Enter") : active instanceof HTMLElement && active.click()
    if (one === "b") return this.says("back") || press("Escape")
    if (one === "start") return this.says("start")
    const by = one === "up" || one === "left" ? -1 : 1
    if (inList) return press(by < 0 ? "ArrowUp" : "ArrowDown")
    if (active?.getAttribute("role") === "slider" && (one === "left" || one === "right")) {
      return press(by < 0 ? "ArrowLeft" : "ArrowRight")
    }
    go(by)
  }
}
