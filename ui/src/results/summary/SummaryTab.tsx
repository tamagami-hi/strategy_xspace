import { useState } from 'react'
import { useAnalysis, useReport } from '../../api/queries/analyses'
import { type TradeFilters, NO_TRADE_FILTERS, useEquity, useFills, useWholeEquity } from '../../api/queries/results'
import type { DayRow, Metric, Metrics } from '../../api/types'
import type { Unknowns } from '../../api/types/unknowns'
import { EquityChart, type Fall } from '../../charts/EquityChart'
import { MARKS_CAPTION } from '../../charts/fillMarks'
import { Card } from '../../components/Card'
import { ReadFailure, failedFirst } from '../../components/ReadFailure'
import { HelpTip } from '../../components/Tooltip'
import { causesLine } from '../../format/causes'
import { partOf } from '../../format/counts'
import { useKept, writeKept } from '../../pages/shell/kept'
import { useNarrow } from '../../pages/shell/narrow'
import { IndicatorPicker } from '../../replay/charts/IndicatorPicker'
import type { IndicatorKey } from '../../replay/charts/indicatorLines'
import resultStyles from '../../styles/results.module.css'
import styles from '../../styles/summary.module.css'
import { Partial } from '../Suite'
import { ThinnedNote } from '../ThinnedNote'
import { metricOf } from '../Tiles'
import { CurveStops } from '../Unknown'
import type { ViewCharts } from '../ChartCard'
import type { TileBasis } from '../tileViews'
import { boundsOf } from '../risk/likely'
import { dteFilter, tradesPlace } from '../tradeFilters'
import { BestWorst } from './BestWorst'
import { ExpiryTable } from './ExpiryTable'
import { PeriodBars } from './PeriodBars'
import { type Fact, factsOf } from './facts'
import { type Period, monthsOf, weeksOf, wonLine } from './periods'
import { type Span, ofManyYears, spanRun } from './span'
import { verdictOf } from './verdict'

const EQUITY_INDICATORS: readonly IndicatorKey[] = ['ladder']
const NO_INDICATORS: readonly IndicatorKey[] = []
const ALWAYS_AVAILABLE = {}
const SCORECARD = 'scorecard'
const SHARPE = `${SCORECARD}.sharpe`
const DONE = 'done'
const MONTHS = 'pnl_by_month'
const WEEKS = 'pnl_by_week'
const LETTERS_UNDER_MONTHS = 30
const LETTERS_UNDER_WEEKS = 72
const HELD_OVERNIGHT = ' A trade held overnight counts on each day it was held; the bar opens the trades entered in it.'

function useSharpeRange(charts: ViewCharts) {
  const id = charts.suite?.analysis_id ?? ''
  const listed = charts.suite?.status
  const analysis = useAnalysis(id, listed !== undefined && listed !== DONE)
  const report = useReport(id, listed === DONE || analysis.data?.status === DONE)
  const item = report.data?.items[SHARPE]
  const failed = (report.data?.failed ?? []).filter((part) => part === SCORECARD)
  return { report, failed, range: item === undefined ? null : boundsOf(item) }
}

function Verdict({ metrics, basis, ran }: { metrics: Metrics; basis: TileBasis; ran: Span | null }) {
  const { line, notes } = verdictOf(metrics, basis.capitalPaise, ran)
  return (
    <Card label="The result">
      <div className={styles.verdict}>
        <strong>{line}</strong>
        {notes.length > 0 && (
          <ul className={styles.notes}>
            {notes.map((note) => (
              <li key={note}>{note}</li>
            ))}
          </ul>
        )}
      </div>
    </Card>
  )
}

function FactTile({ label, value, tone, meaning, tip }: Fact) {
  return (
    <div className={styles.fact} role="group" aria-label={label}>
      <span className={styles.label}>
        {label}
        {tip && <HelpTip about={label} text={tip} />}
      </span>
      <strong data-tone={tone}>{value}</strong>
      {meaning.map((line) => (
        <span key={line} className={styles.meaning}>
          {line}
        </span>
      ))}
    </div>
  )
}

function fallOf(metrics: Metrics | undefined, days: DayRow[] | undefined): Fall | null {
  const episode = metrics?.max_drawdown.episode
  if (!episode?.trough) {
    return null
  }
  const from = episode.start ?? days?.at(0)?.date
  const to = episode.recovery ?? days?.at(-1)?.date
  return from && to ? { from, to } : null
}

function EquityCard({
  run,
  view,
  days,
  metrics,
  basis,
}: {
  run: string
  view: string
  days: DayRow[] | undefined
  metrics: Metrics | undefined
  basis: TileBasis
}) {
  const equity = useEquity(run, view, true)
  const fills = useFills(run)
  const [indicators, setIndicators] = useKept<IndicatorKey[]>(`run:${run}:equity:indicators`, [])
  const [every, setEvery] = useState(false)
  const whole = useWholeEquity(run, view, equity.data?.thinned !== undefined && (every || indicators.length > 0))
  const curve = whole.data ?? equity.data
  const drawn = curve?.thinned ? NO_INDICATORS : indicators
  const [fall, setFall] = useState<Fall | null>(null)
  const next = fallOf(metrics, days)
  if (next?.from !== fall?.from || next?.to !== fall?.to) {
    setFall(next)
  }
  const shown = fills.data?.items.length ?? 0
  const total = fills.data?.total ?? null
  const picker = (
    <IndicatorPicker offered={EQUITY_INDICATORS} chosen={indicators} unavailable={ALWAYS_AVAILABLE} onChosen={setIndicators} atEnd />
  )
  return (
    <Card
      title="Profit so far, day by day"
      description={`The running total in rupees.${next ? ' The shaded part is the biggest fall and the climb back.' : ''} ${MARKS_CAPTION}.`}
      actions={picker}
    >
      <ReadFailure what="The equity curve" query={equity} />
      <ReadFailure what="Every point of the equity curve" query={whole} />
      <ReadFailure what="The fills" query={fills} />
      {!failedFirst(equity) && (
        <EquityChart curve={curve} fills={fills.data?.items} days={days} indicators={drawn} fall={fall} />
      )}
      <ThinnedNote curve={curve} reading={whole.isFetching} onEvery={() => setEvery(true)} />
      {!failedFirst(fills) && total !== null && total > shown && (
        <p className={resultStyles.note}>Marked from the first {partOf(shown, total, 'fills')}</p>
      )}
      <CurveStops curve={curve} unknown={basis.unknown} />
    </Card>
  )
}

function PeriodCard({
  title,
  units,
  metrics,
  metricKey,
  periodsOf,
  unknown,
  room,
  extra,
  onOpen,
}: {
  title: string
  units: string
  metrics: Metrics
  metricKey: string
  periodsOf: (metric: Metric | undefined) => Period[]
  unknown: Unknowns | undefined
  room: number
  extra: string
  onOpen: (period: Period) => void
}) {
  const metric = metricOf(metrics, metricKey)
  if (metric?.value === null) {
    return (
      <Card title={title}>
        <p className={resultStyles.note}>{['Unknown', causesLine(unknown, metricKey)].filter((part) => part !== null).join('. ')}</p>
      </Card>
    )
  }
  const periods = periodsOf(metric)
  if (periods.length === 0) {
    return null
  }
  return (
    <Card title={title} description={`${wonLine(periods, units)}.${extra}`}>
      <PeriodBars label={title} periods={periods} room={room} onOpen={onOpen} />
    </Card>
  )
}

export function SummaryTab({
  run,
  view,
  overnight,
  metrics,
  days,
  basis,
  charts,
  onTrades,
}: {
  run: string
  view: string
  overnight: boolean
  metrics: Metrics | undefined
  days: DayRow[] | undefined
  basis: TileBasis
  charts: ViewCharts
  onTrades: () => void
}) {
  const sharpe = useSharpeRange(charts)
  const narrow = useNarrow()
  const open = (filters: Partial<TradeFilters>) => {
    writeKept(`${tradesPlace(run, view)}:filters`, { ...NO_TRADE_FILTERS, ...filters })
    onTrades()
  }
  const ran = spanRun(days)
  const held = overnight ? HELD_OVERNIGHT : ''
  const openDays = ({ from, to }: Period) => open({ from, to })
  return (
    <>
      {metrics && <Verdict metrics={metrics} basis={basis} ran={ran} />}
      {metrics && (
        <div className={styles.facts} aria-label="The result in figures" role="group">
          {factsOf(metrics, basis, sharpe.range, ran === null || ofManyYears(ran)).map((fact) => (
            <FactTile key={fact.label} {...fact} />
          ))}
        </div>
      )}
      <ReadFailure what="The likely range of the Sharpe ratio" query={sharpe.report} />
      <Partial failed={sharpe.failed} />
      <EquityCard run={run} view={view} days={days} metrics={metrics} basis={basis} />
      {metrics && (
        <div className={styles.pair} data-second="wide">
          <PeriodCard
            title="Profit by month"
            units="months"
            metrics={metrics}
            metricKey={MONTHS}
            periodsOf={monthsOf}
            room={LETTERS_UNDER_MONTHS}
            unknown={basis.unknown}
            extra={held}
            onOpen={openDays}
          />
          <PeriodCard
            title="Profit by week"
            units="weeks"
            metrics={metrics}
            metricKey={WEEKS}
            periodsOf={weeksOf}
            room={narrow ? LETTERS_UNDER_MONTHS : LETTERS_UNDER_WEEKS}
            unknown={basis.unknown}
            extra={` Each bar is one week, named by its Monday.${held}`}
            onOpen={openDays}
          />
        </div>
      )}
      {metrics && (
        <div className={styles.pair}>
          <ExpiryTable run={run} view={view} metrics={metrics} onOpen={(dte) => open(dteFilter(dte))} />
          <BestWorst run={run} view={view} trades={metrics.trades.value} onOpen={(date) => open({ from: date, to: date })} />
        </div>
      )}
    </>
  )
}
