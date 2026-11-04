import { useState } from 'react'
import { ApiError } from '../api/client'
import { type SettingsBody, useAdjustments, useApply } from '../api/queries/results'
import type { Applied, Settings } from '../api/types'
import { DTES, WEEKDAYS, type Weekday, paise } from '../builder/draft'
import { Chips, Choose, Text } from '../builder/fields'
import styles from '../styles/results.module.css'
import { valueText } from './Tiles'
import type { KeptDays } from './tradeFilters'

interface PanelState {
  slippage: string
  scope: SettingsBody['slippage_scope']
  vixOp: 'off' | 'above' | 'below'
  vixValue: string
  vixAt: 'entry' | 'day_open'
  dte: number[]
  weekdays: Weekday[]
  excludedDates: string[] | null
}

const START: PanelState = {
  slippage: '',
  scope: 'every_fill',
  vixOp: 'off',
  vixValue: '',
  vixAt: 'entry',
  dte: [...DTES],
  weekdays: [...WEEKDAYS],
  excludedDates: null,
}

function stateOf(kept: KeptDays | null): PanelState {
  if (kept === null) {
    return START
  }
  return {
    ...START,
    dte: kept.dte ?? START.dte,
    weekdays: (kept.weekdays as Weekday[] | null) ?? START.weekdays,
    excludedDates: kept.excluded_dates,
  }
}

export function settingsOf(state: PanelState): SettingsBody | string {
  const vix = paise(state.vixValue)
  if (state.vixOp !== 'off' && typeof vix !== 'number') {
    return 'Type India VIX as a number with at most two decimals, e.g. 14.00'
  }
  const body: SettingsBody = {
    slippage_scope: state.scope,
    vix: state.vixOp === 'off' || typeof vix !== 'number' ? null : { op: state.vixOp, value_x100: vix, at: state.vixAt },
    dte: state.dte.length === DTES.length ? null : [...state.dte].sort((left, right) => left - right),
    weekdays: state.weekdays.length === WEEKDAYS.length ? null : WEEKDAYS.filter((day) => state.weekdays.includes(day)),
    excluded_dates: state.excludedDates,
  }
  return state.slippage.trim() === '' ? body : { ...body, slippage_pct: state.slippage.trim() }
}

export function settingsText(settings: Settings) {
  const slippage =
    settings.slippage_pct_ppb === null ? 'slippage unset' : `slippage ${settings.slippage_pct_ppb / 10_000_000}%`
  const vix = settings.vix === null ? 'no VIX rule' : `VIX ${settings.vix.op} ${(settings.vix.value_x100 / 100).toFixed(2)}`
  const dte = settings.dte === null ? 'every DTE' : `DTE ${settings.dte.join(', ')}`
  const weekdays = settings.weekdays === null ? 'every weekday' : settings.weekdays.join(', ')
  return `${slippage}; ${vix}; ${dte}; ${weekdays}`
}

function outcome(applied: Applied) {
  const trials = applied.metrics.family_trials
  if (!applied.trial_recorded) {
    return 'These settings were applied before: no trial is recorded, and the view switches to them'
  }
  return `Recorded one more trial of the strategy's family${trials === undefined ? '' : `: ${trials} trials`}`
}

export function AdjustmentsPanel({
  run,
  view,
  onView,
  onApplied,
  kept = null,
  readOnly,
}: {
  run: string
  view: string
  onView: (view: string) => void
  onApplied?: (applied: Applied) => void
  kept?: KeptDays | null
  readOnly: boolean
}) {
  const [state, setState] = useState<PanelState>(() => stateOf(kept))
  const [typed, setTyped] = useState<string | null>(null)
  const adjustments = useAdjustments(run, true)
  const apply = useApply(run)
  const update = (patch: Partial<PanelState>) => setState((current) => ({ ...current, ...patch }))
  function submit() {
    const settings = settingsOf(state)
    if (typeof settings === 'string') {
      setTyped(settings)
      return
    }
    setTyped(null)
    apply.mutate(settings, {
      onSuccess: (applied) => {
        onApplied?.(applied)
        onView(applied.adjustment_id)
      },
    })
  }
  const problem = typed ?? (apply.error instanceof ApiError ? apply.error.message : null)
  return (
    <section aria-label="Adjustments" className={styles.panel}>
      <h3>Adjust the result</h3>
      {!readOnly && (
        <div className={styles.controls}>
          <Text label="Slippage %" value={state.slippage} onChange={(slippage) => update({ slippage })} />
          <Choose
            label="Slippage on"
            value={state.scope}
            options={[
              ['every_fill', 'entries and exits'],
              ['entry_only', 'entries only'],
              ['exit_only', 'exits only'],
            ]}
            onChange={(scope) => update({ scope })}
          />
          <Choose
            label="VIX rule"
            value={state.vixOp}
            options={[
              ['off', 'off'],
              ['above', 'above'],
              ['below', 'below'],
            ]}
            onChange={(vixOp) => update({ vixOp })}
          />
          {state.vixOp !== 'off' && (
            <>
              <Text label="India VIX" value={state.vixValue} onChange={(vixValue) => update({ vixValue })} />
              <Choose
                label="VIX at"
                value={state.vixAt}
                options={[
                  ['entry', 'the entry'],
                  ['day_open', "the day's open"],
                ]}
                onChange={(vixAt) => update({ vixAt })}
              />
            </>
          )}
          <Chips label="Keep DTE" all={DTES} chosen={state.dte} onChange={(dte) => update({ dte })} />
          <Chips label="Keep weekdays" all={WEEKDAYS} chosen={state.weekdays} onChange={(weekdays) => update({ weekdays })} />
          <p className={styles.note}>New settings record one more trial of this strategy's family.</p>
          <button type="button" onClick={submit} disabled={apply.isPending}>
            Apply
          </button>
          {apply.data && <p className={styles.note}>{outcome(apply.data)}</p>}
          {problem && (
            <p role="alert" className={styles.problem}>
              {problem}
            </p>
          )}
        </div>
      )}
      <ul className={styles.adjustments} aria-label="Adjustments of this run">
        <li>
          <button type="button" aria-pressed={view === 'base'} onClick={() => onView('base')}>
            Base view
          </button>
        </li>
        {(adjustments.data?.items ?? []).map((row) => (
          <li key={row.adjustment_id}>
            <button type="button" aria-pressed={view === row.adjustment_id} onClick={() => onView(row.adjustment_id)}>
              {settingsText(row.settings)}
            </button>
            <span className={styles.note}>
              net {valueText(row.metrics.net_pnl)}, {row.metrics.trades.value ?? 'unknown'} trades
            </span>
          </li>
        ))}
      </ul>
    </section>
  )
}
