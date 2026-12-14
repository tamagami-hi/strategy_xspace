import type { ReactNode } from 'react'
import { useEquity } from '../api/queries/results'
import type { DayRow, Metrics } from '../api/types'
import type { Unknowns } from '../api/types/unknowns'
import { CalendarHeatmap } from '../charts/CalendarHeatmap'
import { drawnPart } from '../charts/curve'
import { ReturnHistogram } from '../charts/ReturnHistogram'
import { Card } from '../components/Card'
import { ReadFailure, failedFirst } from '../components/ReadFailure'
import styles from '../styles/results.module.css'
import { AttributionGroup, type AttributionView } from './AttributionGroup'
import { PERFORMANCE, RISK, type Section } from './categories'
import { LineChart, underwater } from './Charts'
import { ScorecardGroup, type ScorecardView } from './ScorecardGroup'
import { SlippageSection } from './slippage/SlippageSection'
import { TileGrid } from './Tiles'
import { type TileBasis, metricTiles } from './tileViews'
import { SECTION_CHARTS } from './decisionCharts'
import { CurveStops, UnknownDays } from './Unknown'
import { ChartCard, type ViewCharts, WorkerChart, WorkerFigure } from './WorkerChart'

function SectionCard({
  section,
  metrics,
  basis,
  children,
}: {
  section: Section
  metrics: Metrics
  basis: TileBasis
  children?: ReactNode
}) {
  return (
    <Card title={section.title} description={section.about}>
      <TileGrid label={section.title} views={metricTiles(section.lines, metrics, basis)} />
      {children}
    </Card>
  )
}

function ReturnCharts({
  days,
  capitalPaise,
  charts,
  unknown,
}: {
  days: DayRow[] | undefined
  capitalPaise: number | null
  charts: ViewCharts
  unknown: Unknowns | undefined
}) {
  return (
    <div className={styles.figures}>
      {days && (
        <>
          <ChartCard title="Calendar" line="Each day's net P&L on its week and weekday.">
            <CalendarHeatmap days={days} />
            <UnknownDays days={days} unknown={unknown} />
          </ChartCard>
          <ChartCard title="Return histogram" line="How the daily net P&L of the days this view kept is spread.">
            <ReturnHistogram days={days} capitalPaise={capitalPaise} />
            <UnknownDays days={days} unknown={unknown} />
          </ChartCard>
        </>
      )}
      <WorkerChart charts={charts} name="charts_monthly" />
    </div>
  )
}

export function PerformanceTab({
  run,
  view,
  delay,
  metrics,
  days,
  basis,
  charts,
  attribution,
  scorecard,
}: {
  run: string
  view: string
  delay: number
  metrics: Metrics | undefined
  days: DayRow[] | undefined
  basis: TileBasis
  charts: ViewCharts
  attribution: AttributionView
  scorecard: ScorecardView
}) {
  if (!metrics) {
    return <p className={styles.note}>Reading the metrics…</p>
  }
  const sections = PERFORMANCE.map((section) => (
    <SectionCard key={section.title} section={section} metrics={metrics} basis={basis}>
      {section.title === 'Returns' && <ReturnCharts days={days} capitalPaise={basis.capitalPaise} charts={charts} unknown={basis.unknown} />}
      {SECTION_CHARTS[section.title] && (
        <div className={styles.figures}>
          {SECTION_CHARTS[section.title].map((name) => (
            <WorkerChart key={name} charts={charts} name={name} />
          ))}
        </div>
      )}
      {section.title === 'Costs' && <SlippageSection run={run} view={view} delay={delay} />}
    </SectionCard>
  ))
  return (
    <>
      <ScorecardGroup {...scorecard} />
      {sections}
      <AttributionGroup {...attribution} />
    </>
  )
}

function AppUnderwater({ run, view, unknown }: { run: string; view: string; unknown: Unknowns | undefined }) {
  const equity = useEquity(run, view, true)
  const values = drawnPart(equity.data?.points ?? []).map((point) => point.equity_paise)
  return (
    <>
      <ReadFailure what="The equity curve" query={equity} />
      {!failedFirst(equity) && <LineChart label="Underwater" values={underwater(values)} caption={false} />}
      <CurveStops curve={equity.data} unknown={unknown} />
    </>
  )
}

function Underwater({ run, view, charts, basis }: { run: string; view: string; charts: ViewCharts; basis: TileBasis }) {
  return (
    <ChartCard title="Underwater" line="How far below its peak the equity stood each day.">
      <WorkerFigure
        charts={charts}
        name="charts_underwater"
        fallback={<AppUnderwater run={run} view={view} unknown={basis.unknown} />}
      />
    </ChartCard>
  )
}

export function RiskTab({
  run,
  view,
  metrics,
  basis,
  charts,
}: {
  run: string
  view: string
  metrics: Metrics | undefined
  basis: TileBasis
  charts: ViewCharts
}) {
  if (!metrics) {
    return <p className={styles.note}>Reading the metrics…</p>
  }
  return RISK.map((section) => (
    <SectionCard key={section.title} section={section} metrics={metrics} basis={basis}>
      {section.title === 'Drawdowns' && <Underwater run={run} view={view} charts={charts} basis={basis} />}
    </SectionCard>
  ))
}
