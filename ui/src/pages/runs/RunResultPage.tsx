import { useParams } from '@tanstack/react-router'
import { useState } from 'react'
import { useAdjustments, useDaily, useEquity, useMetrics, useRun } from '../../api/queries/results'
import { AdjustmentsPanel, settingsText } from '../../results/AdjustmentsPanel'
import { DailyChart, LineChart, underwater } from '../../results/Charts'
import { Tiles, Unverified } from '../../results/Tiles'
import { TradeTable } from '../../results/TradeTable'
import styles from '../../styles/results.module.css'

function ViewName({ run, view }: { run: string; view: string }) {
  const adjustments = useAdjustments(run, true)
  if (view === 'base') {
    return <p className={styles.view}>The base view: the strategy's own filters and slippage percentage</p>
  }
  const row = adjustments.data?.items.find((each) => each.adjustment_id === view)
  return <p className={styles.view}>An adjustment: {row ? settingsText(row.settings) : view}</p>
}

function Results({ run, view }: { run: string; view: string }) {
  const metrics = useMetrics(run, view, true)
  const daily = useDaily(run, view, true)
  const equity = useEquity(run, view, true)
  const detail = useRun(run)
  const values = (equity.data?.points ?? []).map((point) => point.equity_paise)
  return (
    <>
      <ViewName run={run} view={view} />
      {metrics.data && (
        <>
          <Unverified
            metrics={metrics.data.metrics}
            rows={detail.data?.job?.progress?.charge_rows ?? []}
            lots={detail.data?.job?.progress?.lot_size_rows ?? []}
          />
          <Tiles metrics={metrics.data.metrics} />
          {metrics.data.metrics.labels.length > 0 && (
            <p className={styles.note}>{metrics.data.metrics.labels.join('; ')}</p>
          )}
        </>
      )}
      <div className={styles.charts}>
        <LineChart label="Equity" values={values} />
        <LineChart label="Underwater" values={underwater(values)} />
        {daily.data && <DailyChart days={daily.data.days} />}
      </div>
      <TradeTable key={view} run={run} view={view} />
    </>
  )
}

export function RunResultPage() {
  const { id } = useParams({ from: '/signed/runs/$id' })
  const run = useRun(id)
  const [chosen, setChosen] = useState<string | null>(null)
  if (run.isPending) {
    return <p className={styles.note}>Reading the run…</p>
  }
  if (run.isError) {
    return (
      <p role="alert" className={styles.problem}>
        {run.error.message}
      </p>
    )
  }
  const detail = run.data
  const view = chosen ?? detail.current_adjustment_id ?? 'base'
  return (
    <section className={styles.page} aria-label="Run result">
      <h2>{detail.name}</h2>
      <p className={styles.note}>
        {detail.strategy.name}, version {detail.strategy.version}, {detail.date_from} to {detail.date_to}
        {detail.shared_by && `, shared by ${detail.shared_by}`}
      </p>
      {detail.status === 'done' ? (
        <>
          <AdjustmentsPanel run={id} view={view} onView={setChosen} readOnly={detail.shared_by !== null} />
          <Results run={id} view={view} />
        </>
      ) : (
        <p role="status">
          The run is {detail.status}
          {detail.days_total ? `: ${detail.days_done ?? 0} of ${detail.days_total} days` : ''}
          {detail.error ? `: ${detail.error}` : ''}
        </p>
      )}
    </section>
  )
}
