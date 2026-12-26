import type { WhatIfPaise } from '../../api/types/whatif'
import { type DaySeries, reachedBy } from '../../replay/charts/daySeries'
import type { ChartSource } from '../../replay/charts/source'
import type { DayClock } from './dayClock'
import { type Level, levelsIn, unitOf } from './picture'

const MINUTE_MS = 60_000

export type LevelLook = 'peak' | 'still' | 'pivot'

export interface NamedLevel {
  id: string
  words: string
  look: LevelLook
  paise: number | readonly WhatIfPaise[]
  from?: number | null
}

export interface TimedLevels {
  minutes: readonly number[]
  levels: readonly Level[]
}

export interface DrawnLevel extends TimedLevels {
  words: string
  look: LevelLook
  across: boolean
}

export function drawnLevels(levels: readonly NamedLevel[], source: ChartSource, minute: number | null, { origin, closes }: DayClock): DrawnLevel[] {
  const unit = unitOf(source)
  return levels.flatMap(({ words, look, paise, from }): DrawnLevel[] => {
    if (typeof paise === 'number') {
      return [{ words, look, minutes: [from ?? origin, closes], levels: levelsIn(unit, [paise, paise]), across: true }]
    }
    return minute === null ? [] : [{ words, look, minutes: paise.map((_, at) => minute + at * MINUTE_MS), levels: levelsIn(unit, paise), across: false }]
  })
}

type Prices = Pick<DaySeries, 'ts' | 'value'>

function minutesOf(first: number, last: number) {
  return Array.from({ length: Math.max(0, Math.floor((last - first) / MINUTE_MS) + 1) }, (_, at) => first + at * MINUTE_MS)
}

function closesAt({ ts, value }: Prices, minutes: readonly number[]): TimedLevels {
  const levels = minutes.map((minute) => {
    const at = reachedBy(ts, minute) - 1
    return at >= 0 && ts[at] > minute - MINUTE_MS ? value[at] : null
  })
  return { minutes, levels }
}

export function closesSoFar(day: Prices, position: number, { origin }: Pick<DayClock, 'origin'>): TimedLevels {
  const last = Math.floor(position / MINUTE_MS) * MINUTE_MS
  const now = position > Math.max(last, origin) ? [position] : []
  return closesAt(day, [...minutesOf(origin + MINUTE_MS, last), ...now])
}

export function realDay(day: Prices, position: number, { closes }: Pick<DayClock, 'closes'>): TimedLevels {
  const next = Math.floor(position / MINUTE_MS) * MINUTE_MS + MINUTE_MS
  return closesAt(day, [position, ...minutesOf(next, closes)])
}
