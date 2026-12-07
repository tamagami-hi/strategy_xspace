import { useState } from 'react'
import { useCandleDays, useMarketDays } from '../api/queries/market'
import type { UnderlyingEntry } from '../api/types'
import type { CandleDays, DaySource, MarketDay } from '../api/types/replay'
import { type PickerDay, hasNoCandleData, mergedDays, sourcesOf } from './pickerDays'

function daysOf(entry: UnderlyingEntry | undefined) {
  if (entry === undefined) {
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

function candleNoteOf(read: CandleDays | undefined) {
  if (read === undefined) {
    return null
  }
  if (read.reason !== null) {
    return `No minute candles: ${read.reason.message}.`
  }
  return read.unreadable.length === 0 ? null : `These candle folders could not be read, so their days are missing: ${read.unreadable.join(', ')}.`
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

export function useDayChoice(entry: UnderlyingEntry | undefined, first: string, candlesToo: boolean): DayChoice {
  const [date, setDate] = useState(first)
  const [asked, setAsked] = useState<DaySource | null>(null)
  const archive = useMarketDays(daysOf(entry))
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
