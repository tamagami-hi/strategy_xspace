import { type FormEvent, type ReactNode, useState } from 'react'
import type { LegRulesAsked, ReentryType } from '../api/types/book'
import styles from '../styles/simulatorLegs.module.css'
import {
  LEVEL_UNITS,
  type LevelUnit,
  REENTRY_ON,
  REENTRY_TYPES,
  type ReentryChoice,
  type RulesDraft,
  type StepUnit,
  askedOf,
  draftOf,
  stepUnits,
  trails,
  withStopUnit,
} from './legRules'

interface ChooseProps<T extends string> {
  label: string
  value: T
  options: readonly (readonly [T, string])[]
  onChange: (value: T) => void
}

function Choose<T extends string>({ label, value, options, onChange }: ChooseProps<T>) {
  return (
    <label>
      {label}
      <select value={value} onChange={(event) => onChange(event.target.value as T)}>
        {options.map(([each, words]) => (
          <option key={each} value={each}>
            {words}
          </option>
        ))}
      </select>
    </label>
  )
}

function Amount({ label, value, onChange }: { label: string; value: string; onChange: (value: string) => void }) {
  return (
    <label>
      {label}
      <input type="text" inputMode="decimal" value={value} onChange={(event) => onChange(event.target.value)} />
    </label>
  )
}

function Part({ title, children }: { title: string; children: ReactNode }) {
  return (
    <fieldset className={styles.part}>
      <legend>{title}</legend>
      {children}
    </fieldset>
  )
}

interface LegRulesFormProps {
  leg: number
  rules: LegRulesAsked | null
  pending: boolean
  onSave: (rules: LegRulesAsked) => void
  onClear: () => void
}

export function LegRulesForm({ leg, rules, pending, onSave, onClear }: LegRulesFormProps) {
  const [draft, setDraft] = useState<RulesDraft>(() => draftOf(rules))
  const change = (patch: Partial<RulesDraft>) => setDraft({ ...draft, ...patch })
  const asked = askedOf(draft)
  const sent = (event: FormEvent) => {
    event.preventDefault()
    if ('value' in asked) {
      onSave(asked.value)
    }
  }
  const steps = stepUnits(draft.stopUnit)
  return (
    <form aria-label={`Rules of leg ${leg}`} className={styles.form} onSubmit={sent}>
      <Part title="Stop">
        <Choose<LevelUnit> label="Stop in" value={draft.stopUnit} options={LEVEL_UNITS} onChange={(unit) => setDraft(withStopUnit(draft, unit))} />
        {draft.stopUnit !== 'none' && <Amount label="Stop" value={draft.stop} onChange={(stop) => change({ stop })} />}
      </Part>
      <Part title="Target">
        <Choose<LevelUnit> label="Target in" value={draft.targetUnit} options={LEVEL_UNITS} onChange={(targetUnit) => change({ targetUnit })} />
        {draft.targetUnit !== 'none' && <Amount label="Target" value={draft.target} onChange={(target) => change({ target })} />}
      </Part>
      {trails(draft.stopUnit) ? (
        <Part title="Trailing">
          <Choose<StepUnit> label="Steps in" value={draft.trailUnit} options={steps} onChange={(trailUnit) => change({ trailUnit })} />
          {draft.stopUnit === 'none' && <p className={styles.note}>Trailing steps move the stop: choose a stop to trail it.</p>}
          {draft.trailUnit !== 'none' && (
            <>
              <Amount label="Each move in my favour of" value={draft.trailX} onChange={(trailX) => change({ trailX })} />
              <Amount label="moves the stop by" value={draft.trailY} onChange={(trailY) => change({ trailY })} />
            </>
          )}
          <Amount label="Start after (90s, 5m)" value={draft.trailAfter} onChange={(trailAfter) => change({ trailAfter })} />
          <Amount label="Lock at ₹" value={draft.lockAt} onChange={(lockAt) => change({ lockAt })} />
          <Amount label="keeping ₹" value={draft.lockProfit} onChange={(lockProfit) => change({ lockProfit })} />
          <Amount label="then every ₹" value={draft.trailEvery} onChange={(trailEvery) => change({ trailEvery })} />
          <Amount label="keep ₹ more" value={draft.trailBy} onChange={(trailBy) => change({ trailBy })} />
        </Part>
      ) : (
        <p className={styles.note}>A stop on delta does not trail.</p>
      )}
      <Part title="Re-entry">
        <Choose<ReentryChoice> label="Re-enter" value={draft.reentryOn} options={REENTRY_ON} onChange={(reentryOn) => change({ reentryOn })} />
        {draft.reentryOn !== 'none' && (
          <>
            <Choose<ReentryType> label="How" value={draft.reentryType} options={REENTRY_TYPES} onChange={(reentryType) => change({ reentryType })} />
            <Amount label="At most" value={draft.reentryMost} onChange={(reentryMost) => change({ reentryMost })} />
          </>
        )}
      </Part>
      {'problem' in asked && <p className={styles.note}>{asked.problem}</p>}
      <div className={styles.actions}>
        <button type="submit" disabled={'problem' in asked || pending}>
          Save
        </button>
        <button type="button" disabled={rules === null || pending} onClick={onClear}>
          Clear
        </button>
      </div>
    </form>
  )
}
