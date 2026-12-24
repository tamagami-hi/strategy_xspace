import { useMemo } from 'react'
import { useRunCandleDays } from '../../api/queries/market'
import type { Range } from '../../api/queries/strategies'
import type { SetupSpec } from '../../api/types/runs'
import type { DataSides } from './dataGroups'
import { type YearsOffered, spanDates, yearsOffered } from './rangeYears'
import { underlyingOf } from './setup'
import { walkedDates } from './walkedDays'
import { weeklyStartOf } from './weeklyStarts'

export interface RangeDays {
  offered: YearsOffered | null
  weeklyStart: string | null
  waiting: boolean
}

interface Asked {
  spec: SetupSpec | undefined
  archive: Range | null
  sides: DataSides
  timeframe: string
}

export function useRangeDays({ spec, archive, sides, timeframe }: Asked): RangeDays {
  const named = spec && underlyingOf(spec)
  const read = useRunCandleDays(named && sides.minutes ? `${named.kind}:${named.name}` : null, timeframe)
  const weeklyStart = named ? weeklyStartOf(named) : null
  const candles = sides.minutes ? read.data : undefined
  const unread = sides.minutes && read.isPending
  const [from, to] = [archive?.from, archive?.to]
  const offered = useMemo(() => {
    if (unread || spec === undefined) {
      return null
    }
    const seconds = sides.seconds && from !== undefined && to !== undefined ? spanDates({ from, to }) : []
    return yearsOffered([...seconds, ...(candles ? walkedDates(candles, spec) : [])], weeklyStart)
  }, [unread, spec, sides.seconds, from, to, candles, weeklyStart])
  return { offered, weeklyStart, waiting: unread || (sides.minutes && read.isPlaceholderData) }
}
