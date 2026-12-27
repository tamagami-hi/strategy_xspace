import type { PictureAnswer, RankedPath, RankedPaths } from '../../api/types/whatif'
import { rootFontPixels } from '../../charts/figures'
import type { ChartSource } from '../../replay/charts/source'
import type { TimedLevels } from './levels'
import type { Place } from './paint'
import { levelsIn, pictureKey, placesPassed, unitOf } from './picture'

const SLOTS = 10
const REACH_REM = 0.375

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
  const passed = placesPassed(ranked.since_ts, minute, step)
  return ranked.closest.flatMap(({ path, rank }, at) => {
    const values = lists[at]
    const slot = slots.get(path)
    if (values === undefined || slot === undefined) {
      return []
    }
    const ahead = values.slice(passed)
    return [{ path, rank, slot, minutes: ahead.map((_, each) => minute + each * step), levels: levelsIn(unitOf(source), ahead) }]
  })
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
