import type { PathEdges } from '../../api/types/whatif'
import { chartTime } from '../../charts/chartTime'
import { strikeText } from '../../format/strike'
import { istSeconds, istTime } from '../../format/time'
import { type Candle, candleStart } from '../../replay/charts/candles'
import { priceText } from '../../replay/charts/paneChart'
import { type DayClock, minuteOf } from './dayClock'
import type { TimedLevels } from './levels'
import type { Drawing, Level } from './picture'
import type { Strikes } from './strikes'

const APART = '  '
const UNBROKEN = '\u00a0'

export interface RealPrice {
  candles: readonly Candle[]
  strikes: Strikes
  position: number
  bars: boolean
}

export interface NamedLine extends TimedLevels {
  words: string
}

export interface Told {
  when: string
  real: string
  paths: string
}

function levelText(level: Level | undefined) {
  return level === null || level === undefined ? 'unknown' : priceText(level)
}

function edgesText({ lower, upper }: PathEdges, at: number) {
  return `${levelText(lower[at])} to ${levelText(upper[at])}`
}

function candleText({ start, open, high, low, close }: Candle, { bars, strikes }: RealPrice) {
  const prices = bars ? [`O ${priceText(open)}`, `H ${priceText(high)}`, `L ${priceText(low)}`, `C ${priceText(close)}`] : [priceText(close)]
  const strike = strikes.get(start)
  return [...prices, ...(strike === undefined ? [] : [`strike ${strikeText(strike)}`])].join(APART)
}

function candleAt(minute: number, { origin, width }: DayClock, candles: readonly Candle[]) {
  const start = candleStart(minute, origin, width)
  return candles.findLast((candle) => candle.start === start)
}

function traceText(minute: number, { trace }: Drawing) {
  const at = trace?.minutes.indexOf(minute) ?? -1
  return trace === null || at === -1 ? [] : [`Edges as drawn an hour before ${edgesText(trace, at)}`]
}

function pathsTexts(minute: number, { minutes, edges, ninety, half, middle, lines }: Drawing) {
  const at = minutes.findLastIndex((each) => each <= minute)
  const running = lines.filter((line) => line.levels[at] !== null).toReversed()
  return [
    `Edges ${edgesText(edges, at)}`,
    `90 of 100 paths ${edgesText(ninety, at)}`,
    `Half of the paths ${edgesText(half, at)}`,
    `Middle ${levelText(middle[at])}`,
    ...running.map((line) => `${line.words} ${levelText(line.levels[at])}`),
  ]
}

function besideTexts(minute: number, beside: readonly NamedLine[]) {
  return beside.flatMap(({ words, minutes, levels }) => {
    const at = minutes.findLastIndex((each) => each <= minute)
    return at === -1 ? [] : [`${words} ${levelText(levels[at])}`]
  })
}

function whenText(minute: number | null, width: number) {
  if (minute === null) {
    return ''
  }
  return width === 1 ? istSeconds(minute) : istTime(minute)
}

export function toldAt(
  minute: number | null,
  clock: DayClock,
  day: RealPrice,
  drawing: Drawing | null,
  beside: readonly NamedLine[] = [],
): Told {
  const { candles, position } = day
  if (minute === null) {
    const newest = candles.findLast(({ start }) => start <= candleStart(position, clock.origin, clock.width))
    return newest === undefined
      ? { when: '', real: 'no price yet', paths: '' }
      : { when: whenText(minuteOf(chartTime(newest.start), clock), clock.width), real: candleText(newest, day), paths: '' }
  }
  const candle = candleAt(minute, clock, candles)
  const paths = drawing === null ? [] : minute <= drawing.minute ? traceText(minute, drawing) : pathsTexts(minute, drawing)
  return {
    when: whenText(minute, clock.width),
    real: candle === undefined ? (minute <= position ? 'no price' : '') : candleText(candle, day),
    paths: [...paths, ...besideTexts(minute, beside)].map((text) => text.replaceAll(' ', UNBROKEN)).join(APART),
  }
}

export function priceAt(minute: number, clock: DayClock, { candles }: RealPrice, drawing: Drawing | null): number | null {
  const at = drawing?.minutes.findLastIndex((each) => each <= minute) ?? -1
  return candleAt(minute, clock, candles)?.close ?? drawing?.middle[at] ?? candles.at(-1)?.close ?? null
}
