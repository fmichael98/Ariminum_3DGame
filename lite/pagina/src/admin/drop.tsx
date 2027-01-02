import { UploadIcon } from "lucide-react"
import { useState } from "react"
import { Button } from "@/components/ui/button"
import { Progress } from "@/components/ui/progress"
import { cn } from "@/lib/utils"

/** Where a zip is dropped, or chosen; `words` says which. */
export function Drop({ words, disabled, onFile }: { words: string; disabled: boolean; onFile: (file: File) => void }) {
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
        Trascina qui {words}, o <b className="text-foreground">sceglilo</b>
      </span>
    </label>
  )
}

/** How far something is, and a way to give it up. */
export function Bar({ words, part, onStop }: { words: string; part: number | null; onStop: () => void }) {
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
