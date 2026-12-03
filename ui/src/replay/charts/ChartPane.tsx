import { useEffect, useMemo, useRef, useState } from 'react'
import { useChartTheme } from '../../charts/chartTheme'
import { IST_SHIFT_S } from '../../charts/chartTime'
import { FillTip } from '../../charts/FillTip'
import { type Mark, tipLines } from '../../charts/fillMarks'
import { ReadFailure } from '../../components/ReadFailure'
import styles from '../../styles/replayCharts.module.css'
import type { ReplaySession } from '../useReplaySession'
import type { LevelBook } from '../levelBook'
import { type Candle, type Drawn, type LineAt, NOTHING_DRAWN, advance, candleEnd, originOf, seconds, spaced } from './candles'
import { daySlots } from './dayFrame'
import { type DaySeries, reachedBy } from './daySeries'
import { SLOTS } from './indicatorLines'
import { Legend, type LegendVwap, type Reading } from './Legend'
import { ALL_LAYERS, type PaneLook, type Style, WIDTHS, type Width } from './layouts'
import { type ConditionChart, type PaneLevels, blankSeries, mtmSeries } from './paneLevels'
import { boxLines } from './boxes'
import { floorOf } from './priceFloor'
import { StrategyLayers } from './StrategyLayers'
import { useStrategyDrawing } from './useStrategyDrawing'
import { useLineChoices } from './useLineChoices'
import { type AverageLine, type PaneChart, type Pointed, createPaneChart } from './paneChart'
import type { Instrument } from '../../api/types/replay'
import { Measure } from './Measure'
import { type LegChoice, SourcePicker } from './SourcePicker'
import { type ChartSource, hasOwnPrice, sourceKey, sourceName } from './source'
import { useDaySeries } from './useDaySeries'
import { useHandMoves } from './useHandMoves'
import { IndicatorPicker } from './IndicatorPicker'
import { type ShownVwap, usePaneIndicators } from './usePaneIndicators'

const SECOND_MS = 1000
const STYLES: readonly (readonly [Style, string, string])[] = [
  ['candles', 'Candles', 'M7 4v3M7 17v3M5 7h4v10H5zM17 3v5M17 15v6M15 8h4v7h-4z'],
  ['line', 'Line', 'm3 17 5-6 4 4 9-10'],
]
const TO_LATEST = 'M5 5l7 7-7 7M13 5l7 7-7 7'
const TO_FIT = 'M4 9V4h5M20 9V4h-5M4 15v5h5M20 15v5h-5'
const FIT_TITLE = 'Fit: frame the whole day, its bars drawn in as they come, and fit their prices; a drag, a zoom or Latest turns it off'
const RULER = 'M3 17 17 3l4 4L7 21zM7 13l2 2M10 10l2 2M13 7l2 2'
const MEASURE_TITLE = 'Measure: drag from one point to another, or hold Shift and drag; Escape clears it'

export interface PaneProps {
  name: string
  compact: boolean
  session: ReplaySession
  source: ChartSource
  look: PaneLook
  position: number
  spot: number | null
  strikes: readonly number[]
  futures: readonly Instrument[]
  legs: readonly LegChoice[]
  marks: readonly Mark[]
  averages: readonly AverageLine[]
  book: LevelBook
  levels: PaneLevels
  conditions: readonly ConditionChart[]
  books: readonly number[]
  strategy: boolean
  onSource: (source: ChartSource) => void
  onLook: (look: PaneLook) => void
}

interface Progress {
  key: string
  drawn: Drawn
  candles: Candle[]
}

function Glyph({ path }: { path: string }) {
  return (
    <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth={1.75} className={styles.glyph} aria-hidden="true" focusable="false">
      <path d={path} />
    </svg>
  )
}

const ONE_SECOND_ONLY = "a condition's chart draws its lines at the second the engine read them"

function Timeframe({ compact, width, off, onWidth }: { compact: boolean; width: Width; off: boolean; onWidth: (width: Width) => void }) {
  const title = off ? ONE_SECOND_ONLY : undefined
  if (compact) {
    return (
      <select aria-label="Timeframe" title={title} disabled={off} className={styles.timeframe} value={width} onChange={(event) => onWidth(Number(event.target.value) as Width)}>
        {WIDTHS.map(([each, text]) => (
          <option key={each} value={each}>
            {text}
          </option>
        ))}
      </select>
    )
  }
  return (
    <div role="group" aria-label="Timeframe" title={title} className={styles.group}>
      {WIDTHS.map(([each, text]) => (
        <button key={each} type="button" aria-pressed={each === width} disabled={off} onClick={() => onWidth(each)}>
          {text}
        </button>
      ))}
    </div>
  )
}

function styleOf({ width, style }: PaneLook): Style {
  return width === 1 ? 'line' : style
}

function grownBy(candles: Candle[], changed: readonly Candle[]) {
  const first = changed.at(0)
  const kept = first !== undefined && candles.at(-1)?.start === first.start ? candles.slice(0, -1) : candles
  return [...kept, ...changed]
}

function strikeAt(series: DaySeries, ts: number) {
  return series.strike?.[reachedBy(series.ts, ts) - 1] ?? null
}

function valueAt(points: readonly LineAt[], ts: number) {
  let low = 0
  let high = points.length
  while (low < high) {
    const middle = Math.floor((low + high) / 2)
    if (points[middle].ts < ts) {
      low = middle + 1
    } else {
      high = middle
    }
  }
  return points[low]?.ts === ts ? points[low].value : undefined
}

function legendVwapOf(vwap: ShownVwap | null, reading: Reading | null, colour: string): LegendVwap | undefined {
  if (vwap === null || (reading === null && vwap.failed === null)) {
    return undefined
  }
  const value = reading === null ? undefined : valueAt(vwap.points, reading.candle.start)
  const titled = vwap.title === undefined ? {} : { title: vwap.title }
  return { value, colour, failed: vwap.failed, ...titled }
}

function readingOf(
  candles: readonly Candle[],
  series: DaySeries | undefined,
  width: number,
  position: number,
  pointed: Pointed | null,
): Reading | null {
  const start = pointed === null ? null : (pointed.time - IST_SHIFT_S) * SECOND_MS
  const found = start === null ? -1 : candles.findLastIndex((candle) => candle.start <= start)
  const at = found === -1 ? candles.length - 1 : found
  const candle = candles.at(at)
  if (candle === undefined || series === undefined) {
    return null
  }
  return {
    candle,
    before: at > 0 ? candles[at - 1].close : null,
    strike: strikeAt(series, Math.min(candleEnd(candle, width), position)),
  }
}

export function ChartPane({
  name,
  compact,
  session,
  source,
  look,
  position,
  spot,
  strikes,
  futures,
  legs,
  marks,
  averages,
  book,
  levels,
  conditions,
  books,
  strategy,
  onSource,
  onLook,
}: PaneProps) {
  const box = useRef<HTMLDivElement>(null)
  const frame = useRef<HTMLDivElement>(null)
  const chart = useRef<PaneChart | null>(null)
  const [measuring, setMeasuring] = useState(false)
  const progress = useRef<Progress>({ key: '', drawn: NOTHING_DRAWN, candles: [] })
  const [pointed, setPointed] = useState<Pointed | null>(null)
  const [candles, setCandles] = useState<Candle[]>([])
  const theme = useChartTheme()
  const series = useDaySeries(session, source)
  const mtm = useMemo(
    () => (source.kind === 'strategy_mtm' ? mtmSeries(book) : source.kind === 'condition' ? blankSeries(book) : undefined),
    [source.kind, book],
  )
  const seriesData = mtm ?? series.data
  const layers = look.layers ?? ALL_LAYERS
  const style = styleOf(look)
  const origin = originOf(session.grid.first_ts)
  const lastTs = session.grid.last_ts
  const label = sourceName(source, session.underlying)
  const key = `${sourceKey(source)} ${look.width} ${style}`
  const width = source.kind === 'condition' ? 1 : look.width
  const fit = look.fit === true
  const setFit = (next: boolean) => onLook({ ...look, fit: next })
  useHandMoves(frame, fit, measuring, () => setFit(false))

  useEffect(() => {
    if (!box.current) {
      return undefined
    }
    const made = createPaneChart(box.current, style, theme, setPointed)
    chart.current = made
    progress.current = { key: '', drawn: NOTHING_DRAWN, candles: [] }
    return () => {
      made.remove()
      chart.current = null
    }
  }, [style])

  useEffect(() => {
    chart.current?.setFloor(floorOf(source))
  }, [source.kind, style])

  useEffect(() => {
    chart.current?.setTheme(theme)
  }, [theme, style])

  useEffect(() => {
    chart.current?.setWidth(width)
  }, [width, style])

  const slots = useMemo(() => daySlots(origin, lastTs, width), [origin, lastTs, width])
  useEffect(() => {
    chart.current?.setFrame(slots)
  }, [slots, style])

  useEffect(() => {
    chart.current?.setFit(fit)
  }, [fit, style])

  useEffect(() => {
    const made = chart.current
    const before = progress.current
    if (!made || !seriesData) {
      if (made && before.key !== key) {
        made.drawLine([], true)
        progress.current = { key: '', drawn: NOTHING_DRAWN, candles: [] }
        setCandles([])
      }
      return
    }
    const fresh = before.key !== key || position < before.drawn.to
    const from = fresh ? NOTHING_DRAWN : before.drawn
    const grown = advance(seriesData, width, origin, from, position)
    const held = grownBy(fresh ? [] : before.candles, grown.changed)
    const bars = spaced(grown.changed, from.last?.start ?? null, width)
    if (style === 'candles') {
      made.drawBars(bars, fresh)
    } else if (width === 1) {
      made.drawLine(seconds(seriesData, from, position).points, fresh)
    } else {
      made.drawLine(bars.map(({ start, candle }) => ({ ts: start, value: candle?.close ?? null })), fresh)
    }
    progress.current = { key, drawn: grown.drawn, candles: held }
    setCandles(held)
  }, [seriesData, key, style, width, origin, position])

  useEffect(() => {
    if (fit) {
      chart.current?.whole()
    }
  }, [fit, candles, style])

  useEffect(() => {
    chart.current?.setMarks(width > 1 ? marks.map((mark) => ({ ...mark, ts: mark.ts - SECOND_MS })) : marks)
  }, [marks, style, width])

  useEffect(() => {
    chart.current?.setAverages(averages)
  }, [averages, style, theme])


  const { unavailable, vwap } = usePaneIndicators({
    chart,
    session,
    source,
    series: seriesData,
    candles,
    chosen: look.indicators,
    drawn: key,
    width,
    position,
  })

  const reading = useMemo(
    () => readingOf(candles, seriesData, width, position, pointed),
    [candles, seriesData, width, position, pointed],
  )
  const vwapRead = legendVwapOf(vwap, reading, theme.series[SLOTS.vwap % theme.series.length])
  const shownAt = pointed === null || reading === null ? null : reading.candle.start
  const lines = useLineChoices(session.attached, source, levels.lines, look.strategyLines, book.defs)
  const legendLines = useStrategyDrawing({ chart, book, levels, position, origin, width, layers, shown: lines.shown, style, theme, shownAt })
  const pointedBox = pointed && chart.current?.boxAt(pointed.x, pointed.y)
  const boxTold = pointedBox && boxLines(pointedBox, position, candles.at(-1)?.close ?? null)
  const near = (pointed && chart.current?.fillsNear(pointed.x)) || boxTold
  const seen = box.current
  return (
    <section className={styles.pane} aria-label={`Chart ${name}`}>
      <div className={styles.bar}>
        <SourcePicker
          source={source}
          underlying={session.underlying}
          date={session.date}
          strikes={strikes}
          spot={spot}
          legs={legs}
          chained={session.chain !== null}
          futures={futures}
          strategy={strategy}
          conditions={conditions}
          books={books}
          onSource={onSource}
        />
        <Timeframe compact={compact} width={width} off={source.kind === 'condition'} onWidth={(next) => onLook({ ...look, width: next })} />
        <IndicatorPicker
          chosen={look.indicators ?? []}
          unavailable={unavailable}
          onChosen={(indicators) => onLook({ ...look, indicators })}
          lines={lines.choices}
          linesOn={lines.on}
          onLines={(strategyLines) => onLook({ ...look, strategyLines })}
        />
        {strategy && <StrategyLayers layers={layers} onLayers={(next) => onLook({ ...look, layers: next })} />}
        <div role="group" aria-label="Drawn as" className={styles.group}>
          {STYLES.map(([each, text, path]) => (
            <button
              key={each}
              type="button"
              aria-label={text}
              title={text}
              aria-pressed={each === style}
              disabled={width === 1}
              onClick={() => onLook({ ...look, style: each })}
            >
              <Glyph path={path} />
            </button>
          ))}
        </div>
        <div className={styles.group}>
          <button
            type="button"
            aria-label="Latest"
            title="Go to the latest bar"
            onClick={() => {
              chart.current?.latest()
              if (fit) {
                setFit(false)
              }
            }}
          >
            <Glyph path={TO_LATEST} />
          </button>
          <button type="button" aria-label="Fit" title={FIT_TITLE} aria-pressed={fit} onClick={() => setFit(!fit)}>
            <Glyph path={TO_FIT} />
          </button>
          <button type="button" aria-label="Measure" title={MEASURE_TITLE} aria-pressed={measuring} onClick={() => setMeasuring(!measuring)}>
            <Glyph path={RULER} />
          </button>
        </div>
      </div>
      <div ref={frame} className={styles.frame}>
        <div ref={box} role="img" aria-label={label} className={styles.canvas} data-last={candles.at(-1)?.start ?? ''} />
        <Measure frame={frame} canvas={box} chart={chart} drawn={key} width={width} armed={measuring} onUsed={() => setMeasuring(false)} />
        <Legend
          name={label}
          reading={reading}
          priced={hasOwnPrice(source)}
          width={width}
          position={position}
          candles={style === 'candles'}
          vwap={vwapRead}
          strikeSlot={seriesData?.strike != null}
          lines={legendLines}
        />
        <ReadFailure what="The chart" query={series} />
        {series.isPending && mtm === undefined && <p className={styles.reading}>Reading the day…</p>}
        {near && pointed && seen && (
          <FillTip at={{ x: pointed.x, y: pointed.y, width: seen.clientWidth, height: seen.clientHeight, lines: tipLines(near) }} />
        )}
      </div>
    </section>
  )
}
