import type { ReactNode } from "react"
import {
  AlertDialog,
  AlertDialogAction,
  AlertDialogCancel,
  AlertDialogContent,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogHeader,
  AlertDialogTitle,
} from "@/components/ui/alert-dialog"

/** Asks before doing something that is not easily undone. */
export function Ask(props: {
  open: boolean
  onClose: () => void
  title: string
  words: string
  yes: ReactNode
  destructive?: boolean
  onYes: () => void
}) {
  return (
    <AlertDialog open={props.open} onOpenChange={(open) => !open && props.onClose()}>
      <AlertDialogContent>
        <AlertDialogHeader>
          <AlertDialogTitle>{props.title}</AlertDialogTitle>
          <AlertDialogDescription>{props.words}</AlertDialogDescription>
        </AlertDialogHeader>
        <AlertDialogFooter>
          <AlertDialogCancel>Lascia stare</AlertDialogCancel>
          <AlertDialogAction
            className={props.destructive ? "bg-destructive text-white hover:bg-destructive/90" : undefined}
            onClick={props.onYes}
          >
            {props.yes}
          </AlertDialogAction>
        </AlertDialogFooter>
      </AlertDialogContent>
    </AlertDialog>
  )
}
