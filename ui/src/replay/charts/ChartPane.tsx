import { useEffect, useMemo, useRef, useState } from 'react'
import { useChartTheme } from '../../charts/chartTheme'
import { FillTip } from '../../charts/FillTip'
import { type Mark, tipLines } from '../../charts/fillMarks'
import { ReadFailure } from '../../components/ReadFailure'
import styles from '../../styles/replayCharts.module.css'
import type { ReplaySession } from '../useReplaySession'
import type { LevelBook } from '../levelBook'
import { type Candle, type Drawn, NOTHING_DRAWN, advance, originOf, seconds, spaced } from './candles'
import { advanceCandles, paneWidth } from './candleDay'
import { daySlots } from './dayFrame'
import { SLOTS } from './indicatorLines'
import { Legend } from './Legend'
import { ALL_LAYERS, type PaneLook, type Width } from './layouts'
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
import { type ChartSource, hasOwnPrice, isPnl, sourceKey, sourceName } from './source'
import { useDaySeries } from './useDaySeries'
import { useHandMoves } from './useHandMoves'
import { IndicatorPicker } from './IndicatorPicker'
import { usePaneIndicators } from './usePaneIndicators'
import { PaneButtons, Timeframe } from './PaneTools'
import { grownBy, legendVwapOf, readingOf } from './paneReading'
import { minuteDataOf } from '../minuteData'

const SECOND_MS = 1000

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
  const step = session.grid.step_seconds ?? 1
  const chosenWidth = paneWidth(look.width, step)
  const width = source.kind === 'condition' ? 1 : chosenWidth
  const style = chosenWidth === 1 ? 'line' : look.style
  const origin = originOf(session.grid.first_ts)
  const lastTs = session.grid.last_ts
  const label = sourceName(source, session.underlying)
  const key = `${sourceKey(source)} ${chosenWidth} ${style}`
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
    const grown = step > 1 ? advanceCandles(seriesData, width, origin, from, position) : advance(seriesData, width, origin, from, position)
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
  }, [seriesData, key, style, width, origin, position, step])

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
    ladderFactor: look.ladderFactor,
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
          candles={step > 1}
          noChain={session.noChain ?? null}
          futures={futures}
          candleFutures={session.candleFutures}
          noFutures={session.noFutures ?? null}
          strategy={strategy}
          conditions={conditions}
          books={books}
          onSource={onSource}
        />
        <Timeframe compact={compact} width={width as Width} off={source.kind === 'condition'} step={step} onWidth={(next) => onLook({ ...look, width: next })} />
        <IndicatorPicker
          chosen={look.indicators ?? []}
          unavailable={unavailable}
          onChosen={(indicators) => onLook({ ...look, indicators })}
          ladderFactor={look.ladderFactor}
          onLadderFactor={(ladderFactor) => onLook({ ...look, ladderFactor })}
          lines={lines.choices}
          linesOn={lines.on}
          onLines={(strategyLines) => onLook({ ...look, strategyLines })}
          minutes={minuteDataOf(session)}
        />
        {strategy && <StrategyLayers layers={layers} onLayers={(next) => onLook({ ...look, layers: next })} />}
        <PaneButtons
          style={style}
          width={width}
          fit={fit}
          measuring={measuring}
          onStyle={(next) => onLook({ ...look, style: next })}
          onLatest={() => {
            chart.current?.latest()
            if (fit) {
              setFit(false)
            }
          }}
          onFit={setFit}
          onMeasuring={setMeasuring}
        />
      </div>
      <div ref={frame} className={styles.frame}>
        <div ref={box} role="img" aria-label={label} className={styles.canvas} data-last={candles.at(-1)?.start ?? ''} />
        <Measure frame={frame} canvas={box} chart={chart} drawn={key} width={width} pnl={isPnl(source)} armed={measuring} onUsed={() => setMeasuring(false)} />
        <Legend
          name={label}
          reading={reading}
          priced={hasOwnPrice(source)}
          width={width}
          position={position}
          candles={style === 'candles'}
          step={step}
          vwap={vwapRead}
          strikeSlot={seriesData?.strike != null}
          pnl={isPnl(source)}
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
