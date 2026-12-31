import { type Time, type UTCTimestamp, createSeriesMarkers } from 'lightweight-charts'
import type { ChartTheme } from '../../charts/chartTheme'
import { chartTime, tsAt } from '../../charts/chartTime'
import { rootFontPixels } from '../../charts/figures'
import { istSeconds, istTime } from '../../format/time'
import { advanceCandles } from '../../replay/charts/candleDay'
import { type Candle, type Drawn, NOTHING_DRAWN, advance, seconds, spaced } from '../../replay/charts/candles'
import type { DaySeries } from '../../replay/charts/daySeries'
import type { Style } from '../../replay/charts/layouts'
import { createPaneChart } from '../../replay/charts/paneChart'
import { grownBy } from '../../replay/charts/paneReading'
import { type Shown, createCloud } from './cloud'
import { type DayClock, NO_CLOCK, minuteOf, placeIn, tsOf } from './dayClock'
import { type Finished, type Grow, NOTHING_HEARD, barsOfNow, stillForming } from './forming'
import { type NamedLine, type PriceOfNow, type RealPrice, type Told, toldAt } from './reading'
import { NO_STRIKES, type Strikes, changesOf, strikesOn } from './strikes'

const SMALL_REM = { width: 28, height: 15 }
const MOST_MARKS = 4
const MARKED_SHARE = 0.85
const TICK_REM = 0.6875
const MARKS_APART = 2.5
const WITH_SECONDS = 4
const LEAST_BAR = 2
const A_DOT = { position: 'belowBar', shape: 'circle', size: 0.5 } as const
const UNSEEN = 'transparent'
const NO_GRID = { vertLines: { visible: false }, horzLines: { visible: false } }
const HELD_IN_VIEW = { lockVisibleTimeRangeOnResize: true, allowShiftVisibleRangeOnWhitespaceReplacement: false }
const PAGE_SCROLLS = { handleScroll: { mouseWheel: false, vertTouchDrag: false }, handleScale: { mouseWheel: false } }

export interface RealDay {
  key: string
  series: DaySeries | undefined
  position: number
  until: number
  step: number
}

export interface Seen {
  from: number
  to: number
}

export interface SeenHolder {
  current: Seen | null
}

export interface WhatIfPane {
  setTheme: (theme: ChartTheme) => void
  setFloor: (fraction: number | null) => void
  setClock: (clock: DayClock) => void
  setWhole: (on: boolean) => void
  sized: (width: number, height: number) => void
  drawReal: (day: RealDay) => void
  drawNow: (grow: Grow) => void
  drawPaths: (shown: Shown) => void
  lift: (path: number | null) => void
  told: (minute: number | null) => Told
  remove: () => void
}

interface Progress {
  key: string
  drawn: Drawn
  candles: Candle[]
  strikes: Strikes
  finished: Finished | null
}

const NOT_BEGUN: Progress = { key: '', drawn: NOTHING_DRAWN, candles: [], strikes: NO_STRIKES, finished: null }

function marksApart(height: number, root: number) {
  if (height >= SMALL_REM.height * root) {
    return MARKS_APART
  }
  const fewest = (height * MARKED_SHARE) / (MOST_MARKS * TICK_REM * root)
  return Math.max(MARKS_APART, Math.ceil(fewest * 2) / 2)
}

function barsLook(theme: ChartTheme, isNarrow: boolean) {
  const line = theme.muted
  return {
    upColor: isNarrow ? line : UNSEEN,
    downColor: line,
    borderVisible: true,
    borderUpColor: line,
    borderDownColor: line,
    wickUpColor: line,
    wickDownColor: line,
    priceLineColor: line,
  }
}

export function createWhatIfPane(
  box: HTMLElement,
  style: Style,
  theme: ChartTheme,
  seen: SeenHolder,
  onPoint: (minute: number | null, path: number | null) => void,
): WhatIfPane {
  let clock = NO_CLOCK
  let progress = NOT_BEGUN
  let position = Number.NEGATIVE_INFINITY
  let shown: Shown = { drawing: null, levels: [], closest: [] }
  let above: number | null = null
  let colours = theme
  let isSmall = false
  let isNarrow = false
  let isWhole = false
  let apart = MARKS_APART
  let hasWidth = true
  let forming = NOTHING_HEARD
  let barsNow: readonly Candle[] = []

  const pane = createPaneChart(box, style, theme, (pointed) =>
    pointed === null ? onPoint(null, null) : onPoint(minuteOf(pointed.time, clock), cloud.pathAt(pointed.x, pointed.y)),
  )
  const { chart, price, cloud, dots } = pane.attach((made, priced) => {
    const timeFormatter = (time: Time) => {
      const minute = minuteOf(Number(time), clock)
      return minute === null ? '' : clock.width === 1 ? istSeconds(minute) : istTime(minute)
    }
    const tickMarkFormatter = (time: Time, type: number) => {
      const start = tsAt(Number(time))
      return start > clock.last ? '' : type === WITH_SECONDS ? istSeconds(start) : istTime(start)
    }
    made.applyOptions({ ...PAGE_SCROLLS, autoSize: false, grid: NO_GRID, localization: { timeFormatter }, timeScale: { ...HELD_IN_VIEW, tickMarkFormatter } })
    return { chart: made, price: priced, cloud: createCloud(made, theme), dots: createSeriesMarkers(priced, []) }
  })
  const scale = chart.timeScale()

  function priceOfNow(): PriceOfNow | null {
    const [newest, candle] = [forming.at(-1), barsNow.at(-1)]
    return newest === undefined || candle === undefined ? null : { heard: newest.heard, strike: newest.strike, candle }
  }

  const real = (): RealPrice => ({ candles: progress.candles, strikes: progress.strikes, position, bars: style === 'candles' && !isSmall, now: priceOfNow() })

  function beside(): NamedLine[] {
    const line = (shown.ranked ?? shown.closest).find(({ path }) => path === above)
    return [...(shown.moved ?? []), ...(line === undefined ? [] : [{ ...line, words: `Closest ${line.rank}` }])]
  }

  function inView(): Seen | null {
    const range = scale.getVisibleLogicalRange()
    return range === null ? null : { from: tsOf(range.from, clock), to: tsOf(range.to, clock) }
  }

  function framed(place: Seen | null) {
    if (place === null) {
      pane.whole()
      return
    }
    scale.setVisibleLogicalRange({ from: placeIn(place.from, clock), to: placeIn(place.to, clock) })
    seen.current = place
  }

  function dotted() {
    dots.setMarkers(changesOf(progress.strikes).map((start) => ({ ...A_DOT, time: chartTime(start), color: colours.muted })))
  }

  function dressed() {
    if (style === 'candles') {
      price.applyOptions(barsLook(colours, isNarrow))
    }
  }

  function fitted() {
    const range = scale.getVisibleLogicalRange()
    const next = range !== null && scale.width() < LEAST_BAR * (range.to - range.from)
    if (next !== isNarrow) {
      isNarrow = next
      dressed()
    }
  }

  function put({ start, open, high, low, close }: Candle) {
    price.update({ time: chartTime(start) as UTCTimestamp, ...(style === 'candles' ? { open, high, low, close } : { value: close }) })
  }

  function takeBackNow() {
    const { last } = progress.drawn
    const added = barsNow.filter(({ start }) => start !== last?.start).length
    if (added > 0) {
      price.pop(added)
    }
    if (last !== null && added < barsNow.length) {
      put(last)
    }
    barsNow = []
  }

  function putNow() {
    barsNow = barsOfNow(forming, progress.drawn.last, clock)
    barsNow.forEach(put)
  }

  function heldInView(change: () => void) {
    const [place, range] = [seen.current, scale.getVisibleLogicalRange()]
    change()
    if (range !== null) {
      scale.setVisibleLogicalRange(range)
    }
    seen.current = place
  }

  dressed()
  scale.subscribeSizeChange(fitted)
  scale.subscribeVisibleLogicalRangeChange(() => {
    fitted()
    if (seen.current !== null) {
      seen.current = inView() ?? seen.current
    }
  })

  function drawBars({ series, until, step }: RealDay & { series: DaySeries }, fresh: boolean): Omit<Progress, 'key'> {
    const { origin, width } = clock
    const from = fresh ? NOTHING_DRAWN : progress.drawn
    const { changed, drawn } = (step > 1 ? advanceCandles : advance)(series, width, origin, from, until)
    const bars = spaced(changed, from.last?.start ?? null, width)
    if (style === 'candles') {
      pane.drawBars(bars, fresh)
    } else {
      const line = width === 1 ? seconds(series, from, until).points : bars.map(({ start, candle }) => ({ ts: start, value: candle?.close ?? null }))
      pane.drawLine(line, fresh)
    }
    const strikes = strikesOn(fresh ? NO_STRIKES : progress.strikes, series, clock, [from.next, drawn.next])
    const finished = drawn.next === 0 ? null : { ts: series.ts[drawn.next - 1], strike: series.strike?.[drawn.next - 1] ?? null }
    return { drawn, candles: grownBy(fresh ? [] : progress.candles, changed), strikes, finished }
  }

  return {
    setTheme(next) {
      colours = next
      pane.setTheme(next)
      dressed()
      dotted()
      cloud.setTheme(next)
    },
    setFloor: (fraction) => pane.setFloor(fraction),
    setClock(next) {
      const place = seen.current
      clock = next
      pane.setWidth(next.width)
      pane.setFrame(next.slots)
      cloud.setClock(next)
      seen.current = place
    },
    setWhole(on) {
      seen.current = on ? null : (seen.current ?? inView())
      if (on) {
        framed(null)
      }
    },
    sized(width, height) {
      chart.resize(width, height)
      const root = rootFontPixels()
      isSmall = width < SMALL_REM.width * root || height < SMALL_REM.height * root
      const next = marksApart(height, root)
      if (next !== apart) {
        apart = next
        chart.applyOptions({ rightPriceScale: { tickMarkDensity: next } })
      }
      if (width > 0 && !hasWidth) {
        framed(seen.current)
      }
      hasWidth = width > 0
    },
    drawReal(day) {
      const place = seen.current
      const key = `${day.key} ${clock.width}`
      const isFresh = progress.key !== key || day.until < progress.drawn.to
      const { strikes } = progress
      position = day.position
      const { series } = day
      const draw = () => {
        takeBackNow()
        if (series !== undefined) {
          progress = { ...drawBars({ ...day, series }, isFresh), key }
        } else if (isFresh) {
          pane.drawLine([], true)
          progress = NOT_BEGUN
        }
        forming = progress.finished === null ? NOTHING_HEARD : stillForming(forming, progress.finished)
        putNow()
      }
      if (barsNow.length > 0 && !isFresh) {
        heldInView(draw)
      } else {
        draw()
      }
      if (progress.strikes !== strikes) {
        dotted()
      }
      const hasRest = day.until > position
      if (hasRest !== isWhole) {
        isWhole = hasRest
        price.applyOptions({ lastValueVisible: !hasRest })
      }
      cloud.hold(progress.candles.at(-1)?.close ?? null)
      if (isFresh || place === null) {
        framed(place)
      }
    },
    drawNow(grow) {
      const before = barsNow
      forming = progress.finished === null ? NOTHING_HEARD : grow(forming, progress.finished)
      const next = barsOfNow(forming, progress.drawn.last, clock)
      if (before.every(({ start }, at) => next[at]?.start === start)) {
        barsNow = next
        next.slice(Math.max(before.length - 1, 0)).forEach(put)
      } else {
        heldInView(() => {
          takeBackNow()
          putNow()
        })
      }
    },
    drawPaths(next) {
      shown = next
      cloud.draw(next)
      if (seen.current === null) {
        framed(null)
      }
    },
    lift(path) {
      above = path
      cloud.lift(path)
    },
    told: (minute) => toldAt(minute, clock, real(), shown.drawing, beside()),
    remove: () => pane.remove(),
  }
}
