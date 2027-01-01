import { useEffect, useState } from "react"

/** The last thing there was: a window that closes still has its words while it goes. */
export function useLast<T>(now: T | null): T | null {
  const [last, setLast] = useState(now)
  useEffect(() => {
    if (now !== null) setLast(now)
  }, [now])
  return now ?? last
}
