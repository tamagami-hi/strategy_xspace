import { useParams } from '@tanstack/react-router'
import { useState } from 'react'
import { type Access, useAccess, useAdjustments, useDaily, useMetrics, useRun } from '../../api/queries/results'
import { useVersion } from '../../api/queries/runs'
import type { Applied, RunDetail } from '../../api/types'
import { Tabs } from '../../components/Tabs'
import { partOf } from '../../format/counts'
import { AdjustmentsPanel, type KeptFilters } from '../../results/AdjustmentsPanel'
import { AnalysisTab } from '../../results/AnalysisTab'
import { BreakdownsTab } from '../../results/BreakdownsTab'
import { DaysTab } from '../../results/DaysTab'
import { EventsTab } from '../../results/EventsTab'
import { baseSettings, settingsText } from '../../results/panelState'
import { SharePanel } from '../../results/SharePanel'
import { SummaryTab } from '../../results/SummaryTab'
import { type FamilyTrials, Unverified } from '../../results/Tiles'
import { TradesTab } from '../../results/TradesTab'
import type { KeptDays } from '../../results/tradeFilters'
import { FailedRead } from '../../components/FailedRead'
import { ViewName } from '../../results/ViewName'
import styles from '../../styles/results.module.css'
import { DeleteRun } from './DeleteRun'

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

function familyTrials(applied: Applied | null, adjustments: number): FamilyTrials {
  const known = applied?.metrics.family_trials
  return known === undefined ? { count: 1 + adjustments, exact: false } : { count: known, exact: true }
}

function Results({
  detail,
  view,
  applied,
  owner,
  trials,
  onKeep,
}: {
  detail: RunDetail
  view: string
  applied: Applied | null
  owner: boolean
  trials: FamilyTrials
  onKeep: ((kept: KeptDays) => void) | null
}) {
  const [tab, setTab] = useState<Tab>('summary')
  const metrics = useMetrics(detail.id, view, true)
  const daily = useDaily(detail.id, view, true)
  const adjustments = useAdjustments(detail.id, true)
  const row = adjustments.data?.items.find((each) => each.adjustment_id === view)
  const shown = metrics.data?.metrics
  const days = daily.data?.days
  return (
    <>
      <ViewName name={viewTitle(view, row ? settingsText(row.settings) : null)} metrics={shown} />
      <FailedRead what="The metrics" error={metrics.error} />
      <FailedRead what="The days" error={daily.error} />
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
            benchmarkSharpe={detail.benchmark_sharpe}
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
        {tab === 'analysis' && <AnalysisTab key={view} detail={detail} view={view} applied={applied} canRequest={owner} />}
        {tab === 'events' && <EventsTab run={detail.id} />}
      </Tabs>
    </>
  )
}

function Done({ detail, access }: { detail: RunDetail; access: Access }) {
  const [chosen, setChosen] = useState<string | null>(null)
  const [applied, setApplied] = useState<Applied | null>(null)
  const [kept, setKept] = useState<KeptFilters | null>(null)
  const owner = access === 'owner'
  const version = useVersion(detail.strategy.id, owner ? detail.strategy.version : undefined)
  const adjustments = useAdjustments(detail.id, true)
  const strategyType = version.data?.spec.strategy_type.type ?? null
  const view = chosen ?? detail.current_adjustment_id ?? 'base'
  const trials = familyTrials(applied, adjustments.data?.items.length ?? 0)
  const keep = (days: KeptDays) => setKept({ serial: (kept?.serial ?? 0) + 1, days })
  function show(next: string) {
    setKept(null)
    setChosen(next)
  }
  return (
    <>
      <AdjustmentsPanel
        run={detail.id}
        view={view}
        onView={show}
        onApplied={setApplied}
        kept={kept}
        readOnly={!owner}
        base={baseSettings(detail)}
        strategyType={strategyType}
        trials={trials}
      />
      <Results
        detail={detail}
        view={view}
        applied={applied}
        owner={owner}
        trials={trials}
        onKeep={owner && strategyType === 'intraday' ? keep : null}
      />
    </>
  )
}

function Whose({ access, sharedBy }: { access: Access; sharedBy: string | null }) {
  if (access === 'grantee') {
    return <p className={styles.view}>Shared with you by {sharedBy}: read-only</p>
  }
  return access === 'admin' ? <p className={styles.view}>Opened as the admin, read-only: this is another user's run</p> : null
}

function Header({ detail, access }: { detail: RunDetail; access: Access }) {
  const [sharing, setSharing] = useState(false)
  return (
    <>
      <div className={styles.heading}>
        <h2>{detail.name}</h2>
        {access === 'owner' && (
          <div className={styles.ownerActions}>
            <button type="button" aria-expanded={sharing} onClick={() => setSharing(!sharing)}>
              Share
            </button>
            <DeleteRun detail={detail} />
          </div>
        )}
      </div>
      <p className={styles.note}>
        {detail.strategy.name}, version {detail.strategy.version}, {detail.date_from} to {detail.date_to}
      </p>
      <Whose access={access} sharedBy={detail.shared_by} />
      {sharing && <SharePanel run={detail.id} />}
    </>
  )
}

function Result({ detail }: { detail: RunDetail }) {
  const access = useAccess(detail)
  return (
    <section className={styles.page} aria-label="Run result">
      <Header detail={detail} access={access} />
      {detail.status === 'done' ? (
        <Done detail={detail} access={access} />
      ) : (
        <p role="status">
          The run is {detail.status}
          {detail.days_total ? `: ${partOf(detail.days_done ?? 0, detail.days_total, 'days')}` : ''}
          {detail.error ? `: ${detail.error}` : ''}
        </p>
      )}
    </section>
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
  return <Result detail={run.data} />
}
