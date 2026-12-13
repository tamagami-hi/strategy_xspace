import { useState } from 'react'
import { minutesOnly } from '../api/catalogue'
import { useCandleDays, useMarketDays } from '../api/queries/market'
import type { UnderlyingEntry } from '../api/types'
import type { DaySource, MarketDay } from '../api/types/replay'
import { type PickerDay, candleNoteOf, hasNoCandleData, mergedDays, sourcesOf } from './pickerDays'

function daysOf(entry: UnderlyingEntry | undefined) {
  if (entry === undefined || minutesOnly(entry)) {
    return null
  }
  return entry.kind === 'stock' ? 'stocks' : `index:${entry.name}`
}

function candleDaysOf(entry: UnderlyingEntry | undefined) {
  if (entry === undefined) {
    return null
  }
  return `${entry.kind === 'stock' ? 'stock' : 'index'}:${entry.name}`
}

function listedFor(entry: UnderlyingEntry | undefined, days: readonly MarketDay[]) {
  const equity = entry?.kind === 'stock' ? entry.instruments.find((each) => each.instrument === 'equity') : undefined
  if (!equity) {
    return days
  }
  const from = equity.first_date ?? ''
  const to = equity.last_date ?? '9999-12-31'
  return days.filter((day) => day.date >= from && day.date <= to)
}

export interface DayChoice {
  days: PickerDay[]
  labelled: boolean
  stock: boolean
  date: string
  day: PickerDay | null
  sources: DaySource[]
  source: DaySource | null
  problem: Error | null
  candleNote: string | null
  onDate: (date: string) => void
  onSource: (source: DaySource) => void
}

export function useDayChoice(entry: UnderlyingEntry | undefined, first: string, candlesToo: boolean, archiveToo = true): DayChoice {
  const [date, setDate] = useState(first)
  const [asked, setAsked] = useState<DaySource | null>(null)
  const archive = useMarketDays(archiveToo ? daysOf(entry) : null)
  const candleRead = useCandleDays(candlesToo ? candleDaysOf(entry) : null)
  const quiet = hasNoCandleData(candleRead.error)
  const candles = quiet ? [] : (candleRead.data?.days ?? [])
  const days = mergedDays(listedFor(entry, archive.data?.days ?? []), candles)
  const day = days.find((each) => each.date === date) ?? null
  const sources = day === null ? [] : sourcesOf(day)
  const source = asked !== null && sources.includes(asked) ? asked : (sources.at(0) ?? null)
  return {
    days,
    labelled: candles.length > 0,
    stock: entry?.kind === 'stock',
    date,
    day,
    sources,
    source,
    problem: archive.error ?? (quiet ? null : candleRead.error),
    candleNote: candleNoteOf(candleRead.data),
    onDate: (next) => {
      setDate(next)
      setAsked(null)
    },
    onSource: setAsked,
  }
}
