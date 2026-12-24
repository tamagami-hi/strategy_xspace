import { useState } from 'react'
import { isFirstRead } from '../api/queries/firstRead'
import { type Access, useAdjustments, useDaily, useMetrics } from '../api/queries/results'
import { useVersion } from '../api/queries/runs'
import type { Applied, RunDetail } from '../api/types'
import { Drawer } from '../components/Drawer'
import { ReadFailure } from '../components/ReadFailure'
import { Reserved } from '../components/Reserved'
import { Tabs } from '../components/Tabs'
import { AdjustIcon } from '../components/icons'
import { deltaShown } from '../pages/runs/dataChoice'
import { useKept } from '../pages/shell/kept'
import styles from '../styles/results.module.css'
import { AdjustmentsPanel, type KeptFilters, outcome } from './AdjustmentsPanel'
import { BreakdownsTab } from './BreakdownsTab'
import { PerformanceTab, RiskTab } from './CategoryTabs'
import { DaysNotRun } from './DaysNotRun'
import { DaysTab } from './DaysTab'
import { EventsTab } from './EventsTab'
import { GapCrosses } from './GapCrosses'
import { LeftOutCycles } from './LeftOutCycles'
import { LostDays } from './LostDays'
import { type Jump, OverviewTab } from './OverviewTab'
import { baseSettings, settingsText, withChoice } from './panelState'
import { StatisticsTab } from './StatisticsTab'
import type { FamilyTrials } from './tileViews'
import { TradesTab } from './TradesTab'
import type { KeptDays } from './tradeFilters'
import { Unverified } from './Unverified'
import { ViewName } from './ViewName'
import { ViewPicker } from './ViewPicker'
import { analysesOf, attributionOf, marginOf } from './viewAnalyses'
import { useViewCharts } from './WorkerChart'

const TABS = [
  ['overview', 'Overview'],
  ['performance', 'Performance'],
  ['risk', 'Risk'],
  ['trades', 'Trades'],
  ['days', 'Days'],
  ['breakdowns', 'Breakdowns'],
  ['statistics', 'Statistics'],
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

export function useRunView(detail: RunDetail, access: Access) {
  const run = `run:${detail.id}`
  const [chosen, setChosen] = useKept<string | null>(`${run}:view`, null)
  const [applied, setApplied] = useState<Applied | null>(null)
  const [kept, setKept] = useKept<KeptFilters | null>(`${run}:kept`, null)
  const [keeps, setKeeps] = useKept(`${run}:keeps`, 0)
  const [adjusting, setAdjusting] = useKept(`${run}:adjusting`, false)
  const owner = access === 'owner'
  const version = useVersion(detail.strategy.id, owner ? detail.strategy.version : undefined)
  const adjustments = useAdjustments(detail.id, true)
  return {
    detail,
    owner,
    checking: access === 'checking',
    applied,
    kept,
    adjusting,
    view: chosen ?? detail.current_adjustment_id ?? 'base',
    strategyType: version.data?.spec.strategy_type.type ?? null,
    trials: familyTrials(applied, adjustments.data?.items.length ?? 0),
    show(next: string) {
      setKept(null)
      setChosen(next)
      setAdjusting(false)
    },
    keep(days: KeptDays) {
      setKeeps(keeps + 1)
      setKept({ serial: keeps + 1, days })
      setAdjusting(true)
    },
    setApplied,
    setAdjusting,
  }
}

export type RunViewState = ReturnType<typeof useRunView>

export function ViewActions({ state }: { state: RunViewState }) {
  return (
    <>
      <ViewPicker run={state.detail.id} view={state.view} onView={state.show} />
      {(state.owner || state.checking) && (
        <Reserved until={state.checking}>
          <button type="button" aria-haspopup="dialog" onClick={() => state.setAdjusting(true)}>
            <AdjustIcon />
            Adjust
          </button>
        </Reserved>
      )}
    </>
  )
}

function AdjustDrawer({ state }: { state: RunViewState }) {
  const { detail, view, kept, strategyType, trials } = state
  return (
    <Drawer label="Adjust the result" open={state.adjusting} onClose={() => state.setAdjusting(false)}>
      <AdjustmentsPanel
        run={detail.id}
        view={view}
        onView={state.show}
        onApplied={state.setApplied}
        kept={kept}
        base={baseSettings(detail)}
        strategyType={strategyType}
        trials={trials}
      />
    </Drawer>
  )
}

interface Settling {
  data: unknown
  isError: boolean
}

function useShownView(chosen: string, reads: Settling[]) {
  const [shown, setShown] = useState(chosen)
  const settled = reads.every((read) => read.data !== undefined || read.isError)
  if (settled && shown !== chosen) {
    setShown(chosen)
  }
  return settled ? chosen : shown
}

export function RunView({ state }: { state: RunViewState }) {
  const { detail, applied, owner, trials, strategyType } = state
  const [tab, setTab] = useKept<Tab>(`run:${detail.id}:tab`, 'overview')
  const next = [useMetrics(detail.id, state.view, true), useDaily(detail.id, state.view, true)]
  const view = useShownView(state.view, next)
  const metrics = useMetrics(detail.id, view, true)
  const daily = useDaily(detail.id, view, true)
  const adjustments = useAdjustments(detail.id, true)
  const row = adjustments.data?.items.find((each) => each.adjustment_id === view)
  const shown = metrics.data?.metrics
  const days = daily.data?.days
  const charts = useViewCharts(detail, view, applied, owner, metrics.data?.unknown)
  const basis = {
    capitalPaise: detail.capital_paise,
    days: days ?? null,
    trials,
    benchmarkSharpe: detail.benchmark_sharpe,
    unknown: metrics.data?.unknown,
  }
  if (isFirstRead(metrics) || isFirstRead(daily)) {
    return (
      <>
        {owner && <AdjustDrawer state={state} />}
        <p className={styles.note}>Reading the view…</p>
      </>
    )
  }
  return (
    <>
      {owner && <AdjustDrawer state={state} />}
      <div className={styles.viewLine}>
        <ViewName name={viewTitle(view, row ? settingsText(withChoice(row), row.metrics.labels) : null)} metrics={shown} />
        {applied && applied.adjustment_id === view && (
          <p role="status" className={styles.note}>
            {outcome(applied)}
          </p>
        )}
        <ReadFailure what="The adjustments" query={adjustments} />
        <ReadFailure what="The metrics" query={metrics} />
        <ReadFailure what="The days" query={daily} />
        {shown && (
          <>
            <Unverified
              metrics={shown}
              rows={detail.job?.progress?.charge_rows ?? []}
              lots={detail.job?.progress?.lot_size_rows ?? []}
            />
            <LostDays days={days} />
            <DaysNotRun left={daily.data?.not_run} />
            <LeftOutCycles cycles={daily.data?.left_out_cycles} />
            <GapCrosses gaps={daily.data?.crosses_after_gaps} onOpen={() => setTab('days')} />
            {shown.labels.length > 0 && <p className={styles.note}>{shown.labels.join('; ')}</p>}
          </>
        )}
        {detail.candles && <p className={styles.note}>{deltaShown(detail.candles)}</p>}
      </div>
      <Tabs label="Run result" tabs={TABS} chosen={tab} onChoose={setTab}>
        {tab === 'overview' && (
          <OverviewTab
            run={detail.id}
            view={view}
            metrics={shown}
            days={days}
            basis={basis}
            charts={charts}
            margin={{
              run: detail.id,
              adjustment: charts.adjustment,
              margin: marginOf(analysesOf(detail, charts.adjustment, applied)),
              metrics: shown,
              capitalPaise: detail.capital_paise,
              canRequest: owner,
              starts: charts.starts,
              trial: charts.trial,
            }}
            onJump={(to: Jump) => setTab(to)}
          />
        )}
        {tab === 'performance' && (
          <PerformanceTab
            run={detail.id}
            view={view}
            delay={detail.fill_delay_seconds}
            metrics={shown}
            days={days}
            basis={basis}
            charts={charts}
            attribution={{
              run: detail.id,
              adjustment: charts.adjustment,
              attribution: attributionOf(analysesOf(detail, null, applied)),
              days,
              canRequest: owner,
              starts: charts.starts,
              trial: charts.trial,
            }}
            scorecard={{ charts, margin: marginOf(analysesOf(detail, charts.adjustment, applied)) }}
          />
        )}
        {tab === 'risk' && <RiskTab metrics={shown} basis={basis} charts={charts} />}
        {tab === 'trades' && (
          <TradesTab
            key={view}
            run={detail.id}
            view={view}
            from={detail.date_from}
            to={detail.date_to}
            days={days ?? []}
            onKeep={owner && strategyType === 'intraday' ? state.keep : null}
            trial={charts.trial}
          />
        )}
        {tab === 'days' && (
          <DaysTab
            run={detail.id}
            view={view}
            days={days}
            dteBasis={daily.data?.dte_basis}
            gaps={daily.data?.crosses_after_gaps}
          />
        )}
        {tab === 'breakdowns' && <BreakdownsTab run={detail.id} view={view} charts={charts} />}
        {tab === 'statistics' && (
          <StatisticsTab
            key={view}
            detail={detail}
            view={view}
            applied={applied}
            canRequest={owner}
            metrics={shown}
            basis={basis}
          />
        )}
        {tab === 'events' && <EventsTab run={detail.id} trial={charts.trial} />}
      </Tabs>
    </>
  )
}
