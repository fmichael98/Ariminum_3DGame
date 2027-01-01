import { clsx, type ClassValue } from "clsx"
import { twMerge } from "tailwind-merge"

/** Joins Tailwind classes: of two that disagree the later one wins. */
export function cn(...inputs: ClassValue[]) {
  return twMerge(clsx(inputs))
}
