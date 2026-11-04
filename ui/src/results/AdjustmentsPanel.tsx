import { useState } from 'react'
import { type SettingsBody, useAdjustments, useApply } from '../api/queries/results'
import type { AdjustmentRow, Applied, Settings } from '../api/types'
import { Problems } from '../pages/admin/Problems'
import { FailedRead } from '../components/FailedRead'
import { counted } from '../format/counts'
import styles from '../styles/results.module.css'
import { DayFields, SlippageFields } from './PanelFields'
import { NO_SETTINGS, matchOf, settingsOf, settingsText, stateOf, withKept } from './panelState'
import { type FamilyTrials, valueText } from './Tiles'
import type { KeptDays } from './tradeFilters'

const DAY_FILTERS_APPLY = 'intraday'
const STRATEGY_NAMES: Record<string, string> = { btst: 'BTST', positional: 'positional' }

export interface KeptFilters {
  serial: number
  days: KeptDays
}

function outcome(applied: Applied) {
  const trials = applied.metrics.family_trials
  if (!applied.trial_recorded) {
    return 'These settings were applied before: no trial is recorded, and the view switches to them'
  }
  return `Recorded one more trial of the strategy's family${trials === undefined ? '' : `: ${counted(trials, 'trials')}`}`
}

function seedOf(view: string, base: Settings | null, rows: AdjustmentRow[], applied: Applied | undefined) {
  if (view === 'base') {
    return base ?? NO_SETTINGS
  }
  if (applied?.adjustment_id === view) {
    return applied.settings
  }
  return rows.find((row) => row.adjustment_id === view)?.settings ?? null
}

function slippageReason(strategyType: string | null) {
  if (strategyType === null) {
    return 'Reading the strategy: only slippage is offered until then.'
  }
  const name = STRATEGY_NAMES[strategyType] ?? strategyType
  return `A ${name} strategy ran its filters inside the test, so only slippage is adjusted here: changing them is a new version and a new run.`
}

function trialNote(matched: boolean, trials: FamilyTrials) {
  if (matched) {
    return 'These settings are already on this run: applying records nothing and switches to them'
  }
  const after = `${trials.exact ? '' : 'at least '}${counted(trials.count + 1, 'trials')} after it`
  return `This records a new trial of the strategy's family: ${after}`
}

function Controls({
  run,
  seed,
  base,
  rows,
  strategyType,
  trials,
  busy,
  onSend,
  onBase,
}: {
  run: string
  seed: Settings
  base: Settings | null
  rows: AdjustmentRow[]
  strategyType: string | null
  trials: FamilyTrials
  busy: boolean
  onSend: (settings: SettingsBody) => void
  onBase: () => void
}) {
  const [state, setState] = useState(() => stateOf(seed))
  const [typed, setTyped] = useState<string | null>(null)
  const slippageOnly = strategyType !== DAY_FILTERS_APPLY
  const update = (patch: Partial<typeof state>) => setState((current) => ({ ...current, ...patch }))
  const settings = settingsOf(state, slippageOnly)
  const match = matchOf(settings, base, rows, slippageOnly)
  function submit() {
    if (typeof settings === 'string') {
      setTyped(settings)
      return
    }
    setTyped(null)
    if (match === 'base') {
      onBase()
      return
    }
    onSend(settings)
  }
  return (
    <div className={styles.controls}>
      <SlippageFields state={state} update={update} />
      {slippageOnly ? (
        <p className={styles.note}>{slippageReason(strategyType)}</p>
      ) : (
        <DayFields run={run} state={state} update={update} />
      )}
      <p className={styles.note}>{trialNote(match !== null, trials)}</p>
      <button type="button" onClick={submit} disabled={busy}>
        Apply
      </button>
      {typed && (
        <p role="alert" className={styles.problem}>
          {typed}
        </p>
      )}
    </div>
  )
}

function AdjustmentList({
  rows,
  view,
  onView,
}: {
  rows: AdjustmentRow[]
  view: string
  onView: (view: string) => void
}) {
  return (
    <ul className={styles.adjustments} aria-label="Adjustments of this run">
      <li>
        <button type="button" aria-pressed={view === 'base'} onClick={() => onView('base')}>
          Base view
        </button>
      </li>
      {rows.map((row) => (
        <li key={row.adjustment_id}>
          <button type="button" aria-pressed={view === row.adjustment_id} onClick={() => onView(row.adjustment_id)}>
            {settingsText(row.settings)}
          </button>
          <span className={styles.note}>
            net {valueText(row.metrics.net_pnl)}, {counted(row.metrics.trades.value, 'trades')}
          </span>
          <span className={styles.note}>
            win rate {valueText(row.metrics.win_rate)}, drawdown {valueText(row.metrics.max_drawdown)}
            {row.analysis_status && `, analysis ${row.analysis_status}`}
          </span>
        </li>
      ))}
    </ul>
  )
}

export function AdjustmentsPanel({
  run,
  view,
  onView,
  onApplied,
  kept = null,
  readOnly,
  base,
  strategyType,
  trials,
}: {
  run: string
  view: string
  onView: (view: string) => void
  onApplied?: (applied: Applied) => void
  kept?: KeptFilters | null
  readOnly: boolean
  base: Settings | null
  strategyType: string | null
  trials: FamilyTrials
}) {
  const adjustments = useAdjustments(run, true)
  const apply = useApply(run)
  const rows = adjustments.data?.items ?? []
  const seed = seedOf(view, base, rows, apply.data)
  function send(settings: SettingsBody) {
    apply.mutate(settings, {
      onSuccess: (applied) => {
        onApplied?.(applied)
        onView(applied.adjustment_id)
      },
    })
  }
  return (
    <section aria-label="Adjustments" className={styles.panel}>
      <h3>Adjust the result</h3>
      <FailedRead what="The adjustments" error={adjustments.error} />
      {!readOnly && seed === null && <p className={styles.note}>Reading the settings…</p>}
      {!readOnly && seed !== null && (
        <Controls
          key={`${view}:${kept?.serial ?? 0}`}
          run={run}
          seed={withKept(seed, kept?.days ?? null)}
          base={base}
          rows={rows}
          strategyType={strategyType}
          trials={trials}
          busy={apply.isPending}
          onSend={send}
          onBase={() => onView('base')}
        />
      )}
      {apply.data && <p className={styles.note}>{outcome(apply.data)}</p>}
      <Problems error={apply.error} />
      <AdjustmentList rows={rows} view={view} onView={onView} />
    </section>
  )
}
