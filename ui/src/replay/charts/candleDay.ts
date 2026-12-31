import { type Candle, type Drawn, candleStart } from './candles'
import { type DaySeries, reachedBy } from './daySeries'

const SECOND_MS = 1000
const MINUTE = 60

export const FINER_THAN_A_CANDLE = 'a candle day holds one-minute candles, so nothing finer is drawn'

export function widthOff(width: number, step: number) {
  return step > 1 && width < step ? FINER_THAN_A_CANDLE : null
}

export function paneWidth(width: number, step: number) {
  return Math.max(width, step)
}

export function mergedTitle(width: number, step: number) {
  return step > 1 && width > step ? `${width / MINUTE} minutes, merged from one-minute candles` : undefined
}

function summed(left: number | null | undefined, right: number | null | undefined) {
  if (left === undefined || right === undefined) {
    return undefined
  }
  return left === null || right === null ? null : left + right
}

function minuteAt(series: DaySeries, at: number, step: number): Candle | null {
  const close = series.value[at]
  if (close === null) {
    return null
  }
  return {
    start: series.ts[at] - step * SECOND_MS,
    open: series.open?.[at] ?? close,
    high: series.high?.[at] ?? close,
    low: series.low?.[at] ?? close,
    close,
    seconds: step,
    volume: series.volume?.[at],
  }
}

export function merged(bar: Candle, minute: Candle): Candle {
  return {
    ...bar,
    high: Math.max(bar.high, minute.high),
    low: Math.min(bar.low, minute.low),
    close: minute.close,
    seconds: bar.seconds + minute.seconds,
    volume: summed(bar.volume, minute.volume),
  }
}

export function advanceCandles(series: DaySeries, width: number, origin: number, drawn: Drawn, to: number) {
  const step = series.step ?? MINUTE
  const until = reachedBy(series.ts, to)
  const changed: Candle[] = []
  let last = drawn.last
  for (let at = drawn.next; at < until; at += 1) {
    const minute = minuteAt(series, at, step)
    if (minute === null) {
      continue
    }
    const start = candleStart(series.ts[at], origin, width)
    last = last !== null && last.start === start ? merged(last, minute) : { ...minute, start }
    if (changed.at(-1)?.start === start) {
      changed[changed.length - 1] = last
    } else {
      changed.push(last)
    }
  }
  return { changed, drawn: { next: Math.max(drawn.next, until), to, last } satisfies Drawn }
}
