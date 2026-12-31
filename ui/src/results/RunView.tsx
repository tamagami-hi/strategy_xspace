import { useState } from 'react'
import { isFirstRead } from '../api/queries/firstRead'
import { type Access, useAdjustments, useDaily, useMetrics } from '../api/queries/results'
import { useVersion } from '../api/queries/runs'
import type { Applied, RunDetail } from '../api/types'
import type { SetupSpec } from '../api/types/runs'
import { Drawer } from '../components/Drawer'
import { ReadFailure } from '../components/ReadFailure'
import { Reserved } from '../components/Reserved'
import { Tabs } from '../components/Tabs'
import { AdjustIcon } from '../components/icons'
import { deltaShown, entryIvShown } from '../pages/runs/dataChoice'
import { useKept } from '../pages/shell/kept'
import styles from '../styles/results.module.css'
import { AdjustmentsPanel, type KeptFilters, outcome } from './AdjustmentsPanel'
import { AllFigures } from './all/AllFigures'
import { CostsTab } from './costs/CostsTab'
import { baseSettings, settingsText, withChoice } from './panelState'
import { RiskTab } from './risk/RiskTab'
import { StatisticsTab } from './StatisticsTab'
import { SummaryTab } from './summary/SummaryTab'
import type { FamilyTrials } from './tileViews'
import { TradesTab, type TradesPart, partPlace } from './trades/TradesTab'
import type { KeptDays } from './tradeFilters'
import { ViewName } from './ViewName'
import { ViewNotes } from './ViewNotes'
import { ViewPicker } from './ViewPicker'
import { analysesOf, attributionOf, marginOf } from './viewAnalyses'
import { useViewCharts } from './ChartCard'
import { WorksTab } from './works/WorksTab'

const TABS = [
  ['summary', 'Summary'],
  ['trades', 'Trades'],
  ['works', 'When it works'],
  ['risk', 'Risk and confidence'],
  ['costs', 'Costs and margin'],
  ['figures', 'All figures'],
] as const

type Tab = (typeof TABS)[number][0]

const INTRADAY = 'intraday'

function viewTitle(view: string, settings: string | null) {
  if (view === 'base') {
    return "The base view: the strategy's own filters and slippage percentage"
  }
  return `An adjustment: ${settings ?? view}`
}

function indexOf(underlying: SetupSpec['underlying'] | undefined): string | undefined {
  return underlying?.type === 'index' ? underlying.name : undefined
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
    underlying: indexOf(version.data?.spec.underlying),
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
  const { detail, applied, owner, checking, trials, strategyType } = state
  const [tab, setTab] = useKept<Tab>(`run:${detail.id}:tab`, 'summary')
  const [, setPart] = useKept<TradesPart>(partPlace(detail.id), 'trades')
  const openTrades = (part: TradesPart) => {
    setPart(part)
    setTab('trades')
  }
  const next = [useMetrics(detail.id, state.view, true), useDaily(detail.id, state.view, true)]
  const view = useShownView(state.view, next)
  const metrics = useMetrics(detail.id, view, true)
  const daily = useDaily(detail.id, view, true)
  const adjustments = useAdjustments(detail.id, true)
  const row = adjustments.data?.items.find((each) => each.adjustment_id === view)
  const shown = metrics.data?.metrics
  const days = daily.data?.days
  const charts = useViewCharts(detail, view, applied, owner, metrics.data?.unknown)
  const margin = marginOf(analysesOf(detail, charts.adjustment, applied))
  const asked = { run: detail.id, canRequest: owner, starts: charts.starts, trial: charts.trial }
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
          <ViewNotes metrics={shown} days={days} daily={daily.data} detail={detail} onOpenDays={() => openTrades('days')} />
        )}
        {detail.candles && <p className={styles.note}>{deltaShown(detail.candles)}</p>}
        {detail.candles && <p className={styles.note}>{entryIvShown(detail.candles)}</p>}
      </div>
      <Tabs label="Run result" tabs={TABS} chosen={tab} onChoose={setTab}>
        {tab === 'summary' && (
          <SummaryTab
            run={detail.id}
            view={view}
            overnight={strategyType === null ? !owner && !checking : strategyType !== INTRADAY}
            metrics={shown}
            days={days}
            basis={basis}
            charts={charts}
            onTrades={() => openTrades('trades')}
          />
        )}
        {tab === 'trades' && (
          <TradesTab
            run={detail.id}
            view={view}
            from={detail.date_from}
            to={detail.date_to}
            days={days}
            dteBasis={daily.data?.dte_basis}
            gaps={daily.data?.crosses_after_gaps}
            unknown={basis.unknown}
            charts={charts}
            onKeep={owner && strategyType === INTRADAY ? state.keep : null}
          />
        )}
        {tab === 'works' && (
          <WorksTab
            run={detail.id}
            view={view}
            charts={charts}
            attribution={{
              ...asked,
              underlying: state.underlying,
              adjustment: charts.adjustment,
              attribution: attributionOf(analysesOf(detail, null, applied)),
              days,
            }}
          />
        )}
        {tab === 'risk' && <RiskTab metrics={shown} days={days} basis={basis} charts={charts} />}
        {tab === 'costs' && (
          <CostsTab
            run={detail.id}
            view={view}
            delay={detail.fill_delay_seconds}
            metrics={shown}
            basis={basis}
            charts={charts}
            margin={{ ...asked, adjustment: charts.adjustment, margin, metrics: shown, capitalPaise: detail.capital_paise }}
          />
        )}
        {tab === 'figures' && (
          <AllFigures run={detail.id} metrics={shown} basis={basis} charts={charts}>
            <StatisticsTab
              key={view}
              detail={detail}
              view={view}
              applied={applied}
              canRequest={owner}
              suite={charts.suite?.analysis_id ?? null}
            />
          </AllFigures>
        )}
      </Tabs>
    </>
  )
}
