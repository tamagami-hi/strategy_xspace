import { useState } from 'react'
import type { LinePoint } from '../charts/PriceChart'

export function useMtmLine(ts: number, total: number | null) {
  const [line, setLine] = useState<LinePoint[]>([])
  const [seen, setSeen] = useState<string | null>(null)
  const now = `${ts} ${total}`
  if (seen !== now) {
    setSeen(now)
    setLine((drawn) => [...drawn.filter((point) => point.ts < ts), { ts, value: total }])
  }
  return line
}
