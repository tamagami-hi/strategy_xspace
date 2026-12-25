import { useAnalysis, useReport } from '../../api/queries/analyses'
import { type TradeFilters, NO_TRADE_FILTERS } from '../../api/queries/results'
import type { DayRow, Metric, Metrics } from '../../api/types'
import type { Unknowns } from '../../api/types/unknowns'
import { Card } from '../../components/Card'
import { ReadFailure } from '../../components/ReadFailure'
import { HelpTip } from '../../components/Tooltip'
import { causesLine } from '../../format/causes'
import { writeKept } from '../../pages/shell/kept'
import { useNarrow } from '../../pages/shell/narrow'
import resultStyles from '../../styles/results.module.css'
import styles from '../../styles/summary.module.css'
import { Partial } from '../Suite'
import { metricOf } from '../Tiles'
import type { ViewCharts } from '../ChartCard'
import type { TileBasis } from '../tileViews'
import { boundsOf } from '../risk/likely'
import { dteFilter, tradesPlace } from '../tradeFilters'
import { BestWorst } from './BestWorst'
import { EquityCard } from './EquityCard'
import { ExpiryTable } from './ExpiryTable'
import { PeriodBars } from './PeriodBars'
import { type Fact, factsOf } from './facts'
import { type Period, monthsOf, weeksOf, wonLine } from './periods'
import { type Span, ofManyYears, spanRun } from './span'
import { verdictOf } from './verdict'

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
