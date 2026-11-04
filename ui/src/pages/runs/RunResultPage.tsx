import { useParams } from '@tanstack/react-router'
import { useState } from 'react'
import { useAdjustments, useDaily, useMetrics, useRun } from '../../api/queries/results'
import type { Applied, RunDetail } from '../../api/types'
import { Tabs } from '../../components/Tabs'
import { AdjustmentsPanel, settingsText } from '../../results/AdjustmentsPanel'
import { AnalysisTab } from '../../results/AnalysisTab'
import { BreakdownsTab } from '../../results/BreakdownsTab'
import { DaysTab } from '../../results/DaysTab'
import { EventsTab } from '../../results/EventsTab'
import { SummaryTab } from '../../results/SummaryTab'
import { type FamilyTrials, Unverified } from '../../results/Tiles'
import { TradesTab } from '../../results/TradesTab'
import type { KeptDays } from '../../results/tradeFilters'
import { ViewName } from '../../results/ViewName'
import styles from '../../styles/results.module.css'

const TABS = [
  ['summary', 'Summary'],
  ['trades', 'Trades'],
  ['days', 'Days'],
  ['breakdowns', 'Breakdowns'],
  ['analysis', 'Analysis'],
  ['events', 'Events'],
] as const

type Tab = (typeof TABS)[number][0]

function viewTitle(view: string, settings: string | null) {
  if (view === 'base') {
    return "The base view: the strategy's own filters and slippage percentage"
  }
  return `An adjustment: ${settings ?? view}`
}

function Results({
  detail,
  view,
  applied,
  onKeep,
}: {
  detail: RunDetail
  view: string
  applied: Applied | null
  onKeep: ((kept: KeptDays) => void) | null
}) {
  const [tab, setTab] = useState<Tab>('summary')
  const metrics = useMetrics(detail.id, view, true)
  const daily = useDaily(detail.id, view, true)
  const adjustments = useAdjustments(detail.id, true)
  const row = adjustments.data?.items.find((each) => each.adjustment_id === view)
  const shown = metrics.data?.metrics
  const known = shown?.family_trials ?? applied?.metrics.family_trials
  const trials: FamilyTrials = known === undefined
    ? { count: 1 + (adjustments.data?.items.length ?? 0), exact: false }
    : { count: known, exact: true }
  const days = daily.data?.days
  return (
    <>
      <ViewName name={viewTitle(view, row ? settingsText(row.settings) : null)} metrics={shown} />
      {shown && (
        <>
          <Unverified
            metrics={shown}
            rows={detail.job?.progress?.charge_rows ?? []}
            lots={detail.job?.progress?.lot_size_rows ?? []}
          />
          {shown.labels.length > 0 && <p className={styles.note}>{shown.labels.join('; ')}</p>}
        </>
      )}
      <Tabs label="Run result" tabs={TABS} chosen={tab} onChoose={setTab}>
        {tab === 'summary' && (
          <SummaryTab
            run={detail.id}
            view={view}
            metrics={shown}
            days={days}
            capitalPaise={detail.capital_paise}
            trials={trials}
            onAllTrades={() => setTab('trades')}
          />
        )}
        {tab === 'trades' && (
          <TradesTab
            key={view}
            run={detail.id}
            view={view}
            from={detail.date_from}
            to={detail.date_to}
            days={days ?? []}
            onKeep={onKeep}
          />
        )}
        {tab === 'days' && <DaysTab run={detail.id} view={view} days={days} />}
        {tab === 'breakdowns' && <BreakdownsTab run={detail.id} view={view} />}
        {tab === 'analysis' && <AnalysisTab />}
        {tab === 'events' && <EventsTab run={detail.id} />}
      </Tabs>
    </>
  )
}

function Done({ detail }: { detail: RunDetail }) {
  const [chosen, setChosen] = useState<string | null>(null)
  const [applied, setApplied] = useState<Applied | null>(null)
  const [kept, setKept] = useState<{ serial: number; days: KeptDays } | null>(null)
  const view = chosen ?? detail.current_adjustment_id ?? 'base'
  const readOnly = detail.shared_by !== null
  return (
    <>
      <AdjustmentsPanel
        key={kept?.serial}
        run={detail.id}
        view={view}
        onView={setChosen}
        onApplied={setApplied}
        kept={kept?.days ?? null}
        readOnly={readOnly}
      />
      <Results
        detail={detail}
        view={view}
        applied={applied}
        onKeep={readOnly ? null : (days) => setKept({ serial: (kept?.serial ?? 0) + 1, days })}
      />
    </>
  )
}

export function RunResultPage() {
  const { id } = useParams({ from: '/signed/runs/$id' })
  const run = useRun(id)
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
  return (
    <section className={styles.page} aria-label="Run result">
      <h2>{detail.name}</h2>
      <p className={styles.note}>
        {detail.strategy.name}, version {detail.strategy.version}, {detail.date_from} to {detail.date_to}
        {detail.shared_by && `, shared by ${detail.shared_by}`}
      </p>
      {detail.status === 'done' ? (
        <Done detail={detail} />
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
