import type { PictureAnswer, RankedPath, RankedPaths, WhatIfSetting } from '../../api/types/whatif'
import { rootFontPixels } from '../../charts/figures'
import { istTime } from '../../format/time'
import type { ChartSource } from '../../replay/charts/source'
import type { TimedLevels } from './levels'
import type { Place } from './paint'
import { levelsOf, pictureKey } from './picture'

const SLOTS = 10
const REACH_REM = 0.375
const HALF_HOUR_MS = 30 * 60_000
const LEAST_POINTS = 2

export type Slots = ReadonlyMap<number, number>

export interface ClosestLine extends TimedLevels {
  path: number
  rank: number
  slot: number
}

const NO_SLOTS: Slots = new Map()
const known = new WeakMap<RankedPaths, Slots>()
let last = { since: Number.NaN, slots: NO_SLOTS }

export function slotsAfter(held: Slots, paths: readonly RankedPath[]): Slots {
  const taken = new Set(paths.flatMap(({ path }) => held.get(path) ?? []))
  const free = Array.from({ length: SLOTS }, (_, slot) => slot).filter((slot) => !taken.has(slot))
  const came = paths.filter(({ path }) => !held.has(path)).map(({ path }) => path)
  return new Map(paths.map(({ path }) => [path, held.get(path) ?? free[came.indexOf(path)]]))
}

export function slotsOf(ranked: RankedPaths): Slots {
  const found = known.get(ranked)
  if (found !== undefined) {
    return found
  }
  const slots = slotsAfter(last.since === ranked.since_ts ? last.slots : NO_SLOTS, ranked.closest)
  known.set(ranked, slots)
  last = { since: ranked.since_ts, slots }
  return slots
}

export function closestLines({ ranked, charts, minute_ts: minute, step_ms: step }: PictureAnswer, source: ChartSource): ClosestLine[] {
  const lists = charts.find(({ of }) => of === pictureKey(source))?.ranked ?? []
  if (ranked === undefined || ranked === null) {
    return []
  }
  const slots = slotsOf(ranked)
  return ranked.closest.flatMap(({ path, rank }, at) => {
    const values = lists[at]
    const slot = slots.get(path)
    if (values === undefined || slot === undefined) {
      return []
    }
    return [{ path, rank, slot, minutes: values.map((_, each) => minute + each * step), levels: levelsOf(values) }]
  })
}

export function closestUntil({ kind }: Pick<ChartSource, 'kind'>, { days_left: left, closes_ts: closes }: Pick<WhatIfSetting, 'days_left' | 'closes_ts'>): number | null {
  return kind === 'atm_straddle' && left === 0 ? closes - HALF_HOUR_MS : null
}

export function endedAt(lines: readonly ClosestLine[], until: number | null): readonly ClosestLine[] {
  if (until === null) {
    return lines
  }
  return lines.flatMap((line) => {
    const count = line.minutes.filter((minute) => minute <= until).length
    return count < LEAST_POINTS ? [] : [{ ...line, minutes: line.minutes.slice(0, count), levels: line.levels.slice(0, count) }]
  })
}

export function whyClosestEnd(source: Pick<ChartSource, 'kind'>, setting: Pick<WhatIfSetting, 'days_left' | 'closes_ts'>): string[] {
  const until = closestUntil(source, setting)
  return until === null
    ? []
    : [`After ${istTime(until)} on an expiry day this straddle jumps each time its strike changes, on real days as on the paths. So the closest paths end there in its chart.`]
}

export function pathNear(lines: readonly ClosestLine[], { x, y }: Place, left: number, top: number): number | null {
  const near = lines.flatMap(({ path, minutes, levels }) => {
    const [first, last] = [x(minutes[0]), x(minutes[minutes.length - 1])]
    const at = Math.round(((left - first) / Math.max(1, last - first)) * (minutes.length - 1))
    const level = levels[at] ?? null
    const height = level === null ? null : y(level)
    return height === null ? [] : [{ path, away: Math.abs(height - top) }]
  })
  const nearest = near.toSorted((one, other) => one.away - other.away).at(0)
  return nearest !== undefined && nearest.away <= REACH_REM * rootFontPixels() ? nearest.path : null
}
