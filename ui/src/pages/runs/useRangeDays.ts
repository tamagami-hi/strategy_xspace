import { useMemo } from 'react'
import { useRunCandleDays } from '../../api/queries/market'
import type { SetupSpec } from '../../api/types/runs'
import type { DataSides } from './dataGroups'
import { type YearsOffered, spanDates, yearsOffered } from './rangeYears'
import { type RangeStart, firstOf, rangeStartOf } from './rangeStart'
import { type Backing, underlyingOf, wholeRange } from './setup'
import { chainDates, runnableDates, walkedDates } from './walkedDays'
import { weeklyStartOf } from './weeklyStarts'

export interface RangeDays {
  offered: YearsOffered | null
  start: RangeStart | null
  chainFrom: string | null
  waiting: boolean
}

interface Asked {
  spec: SetupSpec | undefined
  whole: Backing
  sides: DataSides
  timeframe: string
}

export function useRangeDays({ spec, whole, sides, timeframe }: Asked): RangeDays {
  const named = spec && underlyingOf(spec)
  const read = useRunCandleDays(named && sides.minutes ? `${named.kind}:${named.name}` : null, timeframe)
  const candles = sides.minutes ? read.data : undefined
  const heldBySeconds = candles && sides.seconds && whole.chainFrom ? [whole.chainFrom] : []
  const held = [...heldBySeconds, ...(candles ? chainDates(candles) : [])]
  const runnable = [...heldBySeconds, ...(candles && spec ? runnableDates(candles, spec) : [])]
  const start = named ? rangeStartOf(named, { held, runnable }) : null
  const chainFrom = firstOf(held)
  const archive = wholeRange(whole)
  const unread = sides.minutes && read.isPending
  const [from, to] = [archive?.from, archive?.to]
  const startsAt = (named && weeklyStartOf(named)) ?? chainFrom
  const offered = useMemo(() => {
    if (unread || spec === undefined) {
      return null
    }
    const seconds = sides.seconds && from !== undefined && to !== undefined ? spanDates({ from, to }) : []
    return yearsOffered([...seconds, ...(candles ? walkedDates(candles, spec) : [])], startsAt)
  }, [unread, spec, sides.seconds, from, to, candles, startsAt])
  return { offered, start, chainFrom, waiting: unread || (sides.minutes && read.isPlaceholderData) }
}
