import { useState } from 'react'
import { type SettingsBody, useAdjustments, useApply } from '../api/queries/results'
import type { AdjustmentRow, Applied, Settings } from '../api/types'
import { Problems } from '../pages/admin/Problems'
import { useKept } from '../pages/shell/kept'
import { ReadFailure } from '../components/ReadFailure'
import { counted } from '../format/counts'
import styles from '../styles/results.module.css'
import { DayFields, SlippageFields, VixFields } from './PanelFields'
import { NO_SETTINGS, matchOf, settingsOf, stateOf, withChoice, withKept } from './panelState'
import type { FamilyTrials } from './tileViews'
import type { KeptDays } from './tradeFilters'

const DAY_FILTERS_APPLY = 'intraday'
const STRATEGY_NAMES: Record<string, string> = { btst: 'BTST', positional: 'positional' }

export interface KeptFilters {
  serial: number
  days: KeptDays
}

export function outcome(applied: Applied) {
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
    return withChoice(applied)
  }
  const row = rows.find((each) => each.adjustment_id === view)
  return row ? withChoice(row) : null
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
  place,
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
  place: string
  run: string
  seed: Settings
  base: Settings | null
  rows: AdjustmentRow[]
  strategyType: string | null
  trials: FamilyTrials
  busy: boolean
  onSend: (settings: SettingsBody, sent: () => void) => void
  onBase: () => void
}) {
  const [state, setState] = useKept(`${place}:state`, () => stateOf(seed))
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
    onSend(settings, () => setState(stateOf(seed)))
  }
  return (
    <div className={styles.adjustForm}>
      <fieldset>
        <legend>Slippage</legend>
        <SlippageFields state={state} update={update} />
      </fieldset>
      {slippageOnly ? (
        <p className={styles.note}>{slippageReason(strategyType)}</p>
      ) : (
        <>
          <fieldset>
            <legend>Market filters</legend>
            <VixFields state={state} update={update} />
          </fieldset>
          <fieldset>
            <legend>Day filters</legend>
            <DayFields run={run} state={state} update={update} />
          </fieldset>
        </>
      )}
      <p className={styles.note}>{trialNote(match !== null, trials)}</p>
      <button type="button" data-variant="primary" onClick={submit} disabled={busy}>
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

export function AdjustmentsPanel({
  run,
  view,
  onView,
  onApplied,
  kept = null,
  base,
  strategyType,
  trials,
}: {
  run: string
  view: string
  onView: (view: string) => void
  onApplied?: (applied: Applied) => void
  kept?: KeptFilters | null
  base: Settings | null
  strategyType: string | null
  trials: FamilyTrials
}) {
  const adjustments = useAdjustments(run, true)
  const apply = useApply(run)
  const rows = adjustments.data?.items ?? []
  const seed = seedOf(view, base, rows, apply.data)
  const place = `run:${run}:adjust:${view}:${kept?.serial ?? 0}`
  function send(settings: SettingsBody, sent: () => void) {
    apply.mutate(settings, {
      onSuccess: (applied) => {
        sent()
        onApplied?.(applied)
        onView(applied.adjustment_id)
      },
    })
  }
  return (
    <section aria-label="Adjustments" className={styles.adjust}>
      <ReadFailure what="The adjustments" query={adjustments} />
      {seed === null && <p className={styles.note}>Reading the settings…</p>}
      {seed !== null && (
        <Controls
          key={place}
          place={place}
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
    </section>
  )
}
