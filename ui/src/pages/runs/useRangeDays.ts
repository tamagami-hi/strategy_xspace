import { useMemo } from 'react'
import { useRunCandleDays } from '../../api/queries/market'
import type { SetupSpec } from '../../api/types/runs'
import type { DataSides } from './dataGroups'
import { type YearsOffered, spanDates, yearsOffered } from './rangeYears'
import { type RangeStart, rangeStartOf } from './rangeStart'
import { type Backing, underlyingOf, wholeRange } from './setup'
import { chainDates, walkedDates } from './walkedDays'

export interface RangeDays {
  offered: YearsOffered | null
  start: RangeStart | null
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
  const start = named ? rangeStartOf(named, [...heldBySeconds, ...(candles ? chainDates(candles) : [])]) : null
  const archive = wholeRange(whole)
  const unread = sides.minutes && read.isPending
  const [from, to, startsAt] = [archive?.from, archive?.to, start?.date ?? null]
  const offered = useMemo(() => {
    if (unread || spec === undefined) {
      return null
    }
    const seconds = sides.seconds && from !== undefined && to !== undefined ? spanDates({ from, to }) : []
    return yearsOffered([...seconds, ...(candles ? walkedDates(candles, spec) : [])], startsAt)
  }, [unread, spec, sides.seconds, from, to, candles, startsAt])
  return { offered, start, waiting: unread || (sides.minutes && read.isPlaceholderData) }
}
