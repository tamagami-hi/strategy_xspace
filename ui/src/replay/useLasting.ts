import { useEffect, useState } from 'react'

export function useLasting(on: boolean, ms: number) {
  const [lasted, setLasted] = useState(false)
  useEffect(() => {
    if (!on) {
      return undefined
    }
    const waiting = setTimeout(() => setLasted(true), ms)
    return () => {
      clearTimeout(waiting)
      setLasted(false)
    }
  }, [on, ms])
  return on && lasted
}
