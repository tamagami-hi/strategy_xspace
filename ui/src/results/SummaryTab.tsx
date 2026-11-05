import { useEquity, useFills } from '../api/queries/results'
import type { DayRow, Metrics } from '../api/types'
import { CalendarHeatmap } from '../charts/CalendarHeatmap'
import { EquityChart } from '../charts/EquityChart'
import { ReturnHistogram } from '../charts/ReturnHistogram'
import { FailedRead } from '../components/FailedRead'
import { partOf } from '../format/counts'
import styles from '../styles/results.module.css'
import { DailyChart, LineChart, underwater } from './Charts'
import { MetricTable } from './MetricTable'
import { type FamilyTrials, Tiles } from './Tiles'
import { TradePreview } from './TradePreview'

function FillsNote({ shown, total }: { shown: number; total: number | null }) {
  return total !== null && total > shown ? (
    <p className={styles.note}>
      The first {partOf(shown, total, 'fills')} are marked
    </p>
  ) : null
}

export function SummaryTab({
  run,
  view,
  metrics,
  days,
  capitalPaise,
  benchmarkSharpe,
  trials,
  onAllTrades,
}: {
  run: string
  view: string
  metrics: Metrics | undefined
  days: DayRow[] | undefined
  capitalPaise: number | null
  benchmarkSharpe: number | null
  trials: FamilyTrials | null
  onAllTrades: () => void
}) {
  const equity = useEquity(run, view, true)
  const fills = useFills(run)
  const values = (equity.data?.points ?? []).map((point) => point.equity_paise)
  return (
    <div className={styles.page}>
      {metrics && <Tiles metrics={metrics} basis={{ capitalPaise, days: days ?? null, trials }} />}
      <FailedRead what="The equity curve" error={equity.error} />
      <FailedRead what="The fills" error={fills.error} />
      {!equity.error && <EquityChart curve={equity.data} fills={fills.data?.items} days={days} />}
      {!fills.error && <FillsNote shown={fills.data?.items.length ?? 0} total={fills.data?.total ?? null} />}
      <div className={styles.charts}>
        {!equity.error && <LineChart label="Underwater" values={underwater(values)} />}
        {days && <DailyChart days={days} />}
      </div>
      {days && (
        <div className={styles.charts}>
          <CalendarHeatmap days={days} />
          <ReturnHistogram days={days} capitalPaise={capitalPaise} />
        </div>
      )}
      {metrics && <MetricTable metrics={metrics} capitalPaise={capitalPaise} benchmarkSharpe={benchmarkSharpe} />}
      <TradePreview run={run} view={view} onAll={onAllTrades} />
    </div>
  )
}
