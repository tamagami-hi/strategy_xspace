import { candleStart } from '../../replay/charts/candles'
import type { DaySeries } from '../../replay/charts/daySeries'
import type { DayClock } from './dayClock'

export type Strikes = ReadonlyMap<number, number>

export const NO_STRIKES: Strikes = new Map()

export function strikesOn(held: Strikes, { ts, value, strike }: DaySeries, { origin, width }: DayClock, [from, to]: readonly [number, number]): Strikes {
  if (strike === null || from >= to) {
    return held
  }
  const strikes = new Map(from === 0 ? [] : held)
  for (let at = from; at < to; at += 1) {
    const paise = strike[at]
    if (paise !== null && value[at] !== null) {
      strikes.set(candleStart(ts[at], origin, width), paise)
    }
  }
  return strikes
}

export function changesOf(strikes: Strikes): number[] {
  const bars = [...strikes]
  return bars.flatMap(([start, paise], at) => (at > 0 && bars[at - 1][1] !== paise ? [start] : []))
}
