import { ApiError } from '../api/client'
import type { SpotUnknown } from '../api/types/market'
import type { CandleDay, CandleDays, DaySource, MarketDay } from '../api/types/replay'

export interface PickerDay {
  date: string
  seconds: MarketDay | null
  candles: CandleDay | null
}

const NOT_FOUND = 404
const NO_CANDLE_DATA = 'unconfigured'
const YEAR_LENGTH = 4
const SPOT_UNKNOWN: Record<SpotUnknown, string> = {
  no_cash_candle: 'no cash candle that day',
  unread: 'its cash candles not read yet',
  refused: 'its cash candle file refused',
}

export function hasNoCandleData(error: Error | null) {
  return error instanceof ApiError && (error.status === NOT_FOUND || error.code === NO_CANDLE_DATA)
}

export function candleNoteOf(read: CandleDays | undefined) {
  if (read === undefined) {
    return null
  }
  if (read.reason !== null) {
    return `No minute candles: ${read.reason.message}.`
  }
  return read.unreadable.length === 0 ? null : `These candle folders could not be read, so their days are missing: ${read.unreadable.join(', ')}.`
}

export function mergedDays(seconds: readonly MarketDay[], candles: readonly CandleDay[]): PickerDay[] {
  const dates = new Set([...seconds.map((day) => day.date), ...candles.map((day) => day.date)])
  return [...dates]
    .toSorted((left, right) => right.localeCompare(left))
    .map((date) => ({
      date,
      seconds: seconds.find((day) => day.date === date) ?? null,
      candles: candles.find((day) => day.date === date) ?? null,
    }))
}

export function expiryOf({ seconds, candles }: PickerDay): string | null {
  return seconds?.expiry ?? candles?.expiry ?? null
}

export function sourcesOf({ seconds, candles }: PickerDay): DaySource[] {
  const usable: DaySource[] = seconds?.axis_trusted ? ['seconds'] : []
  return candles === null ? usable : [...usable, 'candles']
}

function plainText({ date, in_store: stored, axis_trusted: trusted }: MarketDay) {
  if (!trusted) {
    return `${date} (axis untrusted, left out)`
  }
  return stored ? date : `${date} (not stored yet, slower)`
}

function secondsPart({ in_store: stored, axis_trusted: trusted }: MarketDay) {
  if (!trusted) {
    return 'seconds left out, axis untrusted'
  }
  return stored ? 'seconds' : 'seconds, not stored yet, slower'
}

function candlesPart({ chain, spot_unknown: unknown }: CandleDay, stock: boolean) {
  if (stock && unknown) {
    return `minute candles, spot unknown: ${SPOT_UNKNOWN[unknown]}`
  }
  return chain || stock ? 'minute candles' : 'minute candles, spot only'
}

export function dayText(day: PickerDay, labelled: boolean, stock: boolean) {
  if (!labelled && day.seconds !== null) {
    return plainText(day.seconds)
  }
  const parts = [day.seconds && secondsPart(day.seconds), day.candles && candlesPart(day.candles, stock)].filter((part) => part !== null)
  const plain = parts.every((part) => !part.includes(','))
  return `${day.date} (${parts.join(plain ? ' and ' : '; ')})`
}

export function byYear<Day extends { date: string }>(days: readonly Day[]): [string, Day[]][] {
  const years = new Map<string, Day[]>()
  for (const day of days) {
    const year = day.date.slice(0, YEAR_LENGTH)
    years.set(year, [...(years.get(year) ?? []), day])
  }
  return [...years]
}
