import { useState } from 'react'
import { useBreakdown, useEquity, useFills, useWholeEquity } from '../api/queries/results'
import type { DayRow, Metrics } from '../api/types'
import { EquityChart } from '../charts/EquityChart'
import { MARKS_CAPTION } from '../charts/fillMarks'
import { Card } from '../components/Card'
import { ReadFailure, failedFirst } from '../components/ReadFailure'
import { counted, partOf } from '../format/counts'
import { reasonName } from '../format/reasons'
import { useKept } from '../pages/shell/kept'
import { IndicatorPicker } from '../replay/charts/IndicatorPicker'
import type { IndicatorKey } from '../replay/charts/indicatorLines'
import styles from '../styles/results.module.css'
import { HEADLINE } from './categories'
import { DailyChart } from './Charts'
import { MarginGroup, type MarginView } from './MarginGroup'
import { TileGrid, valueText } from './Tiles'
import { CurveStops, UnknownDays } from './Unknown'
import { ThinnedNote } from './ThinnedNote'
import { type TileBasis, metricTiles } from './tileViews'
import { type ViewCharts, WorkerChart } from './WorkerChart'

export type Jump = 'risk' | 'breakdowns'

const EQUITY_INDICATORS: readonly IndicatorKey[] = ['ladder']
const NO_INDICATORS: readonly IndicatorKey[] = []
const ALWAYS_AVAILABLE = {}

function FillsNote({ shown, total }: { shown: number; total: number | null }) {
  return total !== null && total > shown ? (
    <p className={styles.note}>Marked from the first {partOf(shown, total, 'fills')}</p>
  ) : null
}

function LookNext({
  run,
  view,
  metrics,
  onJump,
}: {
  run: string
  view: string
  metrics: Metrics
  onJump: (to: Jump) => void
}) {
  const reasons = useBreakdown(run, view, 'exit_reason')
  const episode = metrics.max_drawdown.episode
  const busiest = (reasons.data?.rows ?? []).toSorted((left, right) => right.trades - left.trades).at(0)
  const trades = metrics.legs?.value ?? metrics.trades.value
  return (
    <div className={styles.lookNext} aria-label="What to look at next" role="note">
      <span className={styles.lookLabel}>Look at next</span>
      {episode?.start && (
        <button type="button" data-variant="ghost" onClick={() => onJump('risk')}>
          The worst drawdown, {valueText(metrics.max_drawdown)} from {episode.start} to {episode.trough ?? '?'}
        </button>
      )}
      {busiest && (
        <button type="button" data-variant="ghost" onClick={() => onJump('breakdowns')}>
          The busiest exit reason, {reasonName(busiest.key)}:{' '}
          {typeof trades === 'number' ? partOf(busiest.trades, trades, 'legs') : counted(busiest.trades, 'legs')}
        </button>
      )}
    </div>
  )
}

export function OverviewTab({
  run,
  view,
  metrics,
  days,
  basis,
  charts,
  margin,
  onJump,
}: {
  run: string
  view: string
  metrics: Metrics | undefined
  days: DayRow[] | undefined
  basis: TileBasis
  charts: ViewCharts
  margin: MarginView
  onJump: (to: Jump) => void
}) {
  const equity = useEquity(run, view, true)
  const fills = useFills(run)
  const [indicators, setIndicators] = useKept<IndicatorKey[]>(`run:${run}:equity:indicators`, [])
  const [every, setEvery] = useState(false)
  const whole = useWholeEquity(run, view, equity.data?.thinned !== undefined && (every || indicators.length > 0))
  const curve = whole.data ?? equity.data
  const drawn = curve?.thinned ? NO_INDICATORS : indicators
  const picker = (
    <IndicatorPicker offered={EQUITY_INDICATORS} chosen={indicators} unavailable={ALWAYS_AVAILABLE} onChosen={setIndicators} atEnd />
  )
  return (
    <>
      {metrics && <TileGrid label="Headline metrics" views={metricTiles(HEADLINE, metrics, basis)} />}
      {metrics && <LookNext run={run} view={view} metrics={metrics} onJump={onJump} />}
      <MarginGroup {...margin} />
      <Card title="Equity" description={`The view's equity through the range. ${MARKS_CAPTION}.`} actions={picker}>
        <ReadFailure what="The equity curve" query={equity} />
        <ReadFailure what="Every point of the equity curve" query={whole} />
        <ReadFailure what="The fills" query={fills} />
        {!failedFirst(equity) && <EquityChart curve={curve} fills={fills.data?.items} days={days} indicators={drawn} />}
        <ThinnedNote curve={curve} reading={whole.isFetching} onEvery={() => setEvery(true)} />
        {!failedFirst(fills) && <FillsNote shown={fills.data?.items.length ?? 0} total={fills.data?.total ?? null} />}
        <CurveStops curve={curve} unknown={basis.unknown} />
      </Card>
      {days && (
        <Card title="Daily P&L" description="Each day's net P&L; a day the filters removed is greyed.">
          <DailyChart days={days} caption={false} />
          <UnknownDays days={days} unknown={basis.unknown} />
        </Card>
      )}
      {basis.capitalPaise !== null && <WorkerChart charts={charts} name="charts_equity_percent" />}
    </>
  )
}
