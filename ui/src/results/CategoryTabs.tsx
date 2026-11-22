import type { ReactNode } from 'react'
import { useEquity } from '../api/queries/results'
import type { DayRow, Metrics } from '../api/types'
import { CalendarHeatmap } from '../charts/CalendarHeatmap'
import { ReturnHistogram } from '../charts/ReturnHistogram'
import { Card } from '../components/Card'
import { FailedRead } from '../components/FailedRead'
import styles from '../styles/results.module.css'
import { PERFORMANCE, RISK, type Section } from './categories'
import { LineChart, underwater } from './Charts'
import { TileGrid } from './Tiles'
import { type TileBasis, metricTiles } from './tileViews'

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

function ReturnCharts({ days, capitalPaise }: { days: DayRow[] | undefined; capitalPaise: number | null }) {
  if (!days) {
    return null
  }
  return (
    <div className={styles.charts}>
      <CalendarHeatmap days={days} />
      <ReturnHistogram days={days} capitalPaise={capitalPaise} />
    </div>
  )
}

export function PerformanceTab({
  metrics,
  days,
  basis,
}: {
  metrics: Metrics | undefined
  days: DayRow[] | undefined
  basis: TileBasis
}) {
  if (!metrics) {
    return <p className={styles.note}>Reading the metrics…</p>
  }
  return PERFORMANCE.map((section) => (
    <SectionCard key={section.title} section={section} metrics={metrics} basis={basis}>
      {section.title === 'Returns' && <ReturnCharts days={days} capitalPaise={basis.capitalPaise} />}
    </SectionCard>
  ))
}

function Underwater({ run, view }: { run: string; view: string }) {
  const equity = useEquity(run, view, true)
  if (equity.error) {
    return <FailedRead what="The equity curve" error={equity.error} />
  }
  const values = (equity.data?.points ?? []).map((point) => point.equity_paise)
  return <LineChart label="Underwater" values={underwater(values)} />
}

export function RiskTab({
  run,
  view,
  metrics,
  basis,
}: {
  run: string
  view: string
  metrics: Metrics | undefined
  basis: TileBasis
}) {
  if (!metrics) {
    return <p className={styles.note}>Reading the metrics…</p>
  }
  return RISK.map((section) => (
    <SectionCard key={section.title} section={section} metrics={metrics} basis={basis}>
      {section.title === 'Drawdowns' && <Underwater run={run} view={view} />}
    </SectionCard>
  ))
}
