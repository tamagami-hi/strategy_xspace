import { type DaySeries, reachedBy } from './daySeries'

const SECOND_MS = 1000
const QUARTER_MS = 900_000

export interface Candle {
  start: number
  open: number
  high: number
  low: number
  close: number
  seconds: number
  volume?: number | null
}

export interface Drawn {
  next: number
  to: number
  last: Candle | null
}

export const NOTHING_DRAWN: Drawn = { next: 0, to: Number.NEGATIVE_INFINITY, last: null }

export function originOf(firstTs: number) {
  return Math.floor(firstTs / QUARTER_MS) * QUARTER_MS
}

export function candleStart(ts: number, origin: number, width: number) {
  if (width === 1) {
    return ts
  }
  const span = width * SECOND_MS
  return origin + Math.floor((ts - SECOND_MS - origin) / span) * span
}

export function candleEnd(candle: Candle, width: number) {
  return width === 1 ? candle.start : candle.start + width * SECOND_MS
}

function opened(start: number, value: number): Candle {
  return { start, open: value, high: value, low: value, close: value, seconds: 1 }
}

function grown(candle: Candle, value: number): Candle {
  return {
    ...candle,
    high: Math.max(candle.high, value),
    low: Math.min(candle.low, value),
    close: value,
    seconds: candle.seconds + 1,
  }
}

export function advance(series: DaySeries, width: number, origin: number, drawn: Drawn, to: number) {
  const until = reachedBy(series.ts, to)
  const changed: Candle[] = []
  let last = drawn.last
  for (let at = drawn.next; at < until; at += 1) {
    const value = series.value[at]
    const ts = series.ts[at]
    if (value === null || (width > 1 && ts <= origin)) {
      continue
    }
    const start = candleStart(ts, origin, width)
    last = last !== null && last.start === start ? grown(last, value) : opened(start, value)
    if (changed.at(-1)?.start === start) {
      changed[changed.length - 1] = last
    } else {
      changed.push(last)
    }
  }
  return { changed, drawn: { next: Math.max(drawn.next, until), to, last } satisfies Drawn }
}

export interface Bar {
  start: number
  candle: Candle | null
}

export function spaced(candles: readonly Candle[], last: number | null, width: number): Bar[] {
  const span = width * SECOND_MS
  const bars: Bar[] = []
  let before = last
  for (const candle of candles) {
    for (let start = (before ?? candle.start) + span; start < candle.start; start += span) {
      bars.push({ start, candle: null })
    }
    bars.push({ start: candle.start, candle })
    before = candle.start
  }
  return bars
}

export function isGapped(candle: Candle, width: number, to: number) {
  return width > 1 && candleEnd(candle, width) <= to && candle.seconds < width
}

export interface LineAt {
  ts: number
  value: number | null
}

export function seconds(series: DaySeries, drawn: Drawn, to: number): { points: LineAt[]; drawn: Drawn } {
  const until = reachedBy(series.ts, to)
  const points: LineAt[] = []
  for (let at = drawn.next; at < until; at += 1) {
    const ts = series.ts[at]
    const before = at > 0 ? series.ts[at - 1] : ts
    for (let missing = before + SECOND_MS; missing < ts; missing += SECOND_MS) {
      points.push({ ts: missing, value: null })
    }
    points.push({ ts, value: series.value[at] })
  }
  return { points, drawn: { next: Math.max(drawn.next, until), to, last: null } }
}
