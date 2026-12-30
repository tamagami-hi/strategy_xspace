import { useEffect, useState } from 'react'

const SETTLES_AFTER_MS = 250

export function useSettled<Value>(value: Value) {
  const [settled, setSettled] = useState(value)
  useEffect(() => {
    const waiting = setTimeout(() => setSettled(value), SETTLES_AFTER_MS)
    return () => clearTimeout(waiting)
  }, [value])
  return settled
}
