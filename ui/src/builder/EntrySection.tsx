import styles from '../styles/builder.module.css'
import { BreakoutFields } from './BreakoutFields'
import { type Draft, type EntryKind, type LegDraft, toDocument } from './draft'
import { ExpressionField } from './ExpressionField'
import { Choose, Numeric, Section } from './fields'
import type { FormProps } from './TimingSection'

const KINDS: readonly (readonly [EntryKind, string])[] = [
  ['at_time', 'Immediate at the entry time'],
  ['momentum', 'Simple momentum on a leg'],
  ['overall_momentum', 'Overall momentum'],
  ['range_breakout', 'Range breakout'],
  ['condition', 'An expression'],
]

const MOVES = [
  ['points_down', 'down'],
  ['points_up', 'up'],
] as const

function immediate(each: LegDraft): LegDraft {
  return { ...each, momentum: 'none', momentumValue: '' }
}

function entryPatch(draft: Draft, entryKind: EntryKind): Partial<Draft> {
  if (entryKind === 'at_time') {
    return { entryKind, legs: draft.legs.map(immediate), lazyLegs: draft.lazyLegs.map(immediate) }
  }
  return { entryKind, entry: 'between' }
}

function Condition({ draft, update, spec }: Pick<FormProps, 'draft' | 'update'> & { spec: unknown }) {
  return (
    <>
      <ExpressionField label="Expression" value={draft.expr} onChange={(expr) => update({ expr })} spec={spec} path="/entry/expr" />
      <Numeric label="Entries a day, at most" value={draft.maxEntries} onChange={(maxEntries) => update({ maxEntries })} path="/entry/max_entries" />
      <p className={styles.note}>Fires when it turns true, never while its legs are open.</p>
    </>
  )
}

function Exits({ draft, update, spec }: Pick<FormProps, 'draft' | 'update'> & { spec: unknown }) {
  const change = (index: number, expr: string) =>
    update({ exits: draft.exits.map((each, at) => (at === index ? { ...each, expr } : each)) })
  return (
    <>
      {draft.exits.map((each, index) => (
        <div key={index} className={styles.row}>
          <ExpressionField
            label={`Exit condition ${index + 1}`}
            value={each.expr}
            onChange={(expr) => change(index, expr)}
            spec={spec}
            path={`/exit_conditions/${index}/expr`}
          />
          <button type="button" onClick={() => update({ exits: draft.exits.filter((_, at) => at !== index) })}>
            Remove exit condition {index + 1}
          </button>
        </div>
      ))}
      <div className={styles.row}>
        <button type="button" onClick={() => update({ exits: [...draft.exits, { expr: '', exit: 'all' }] })}>
          Add an exit condition
        </button>
      </div>
    </>
  )
}

export function EntrySection({ draft, update, issues }: FormProps) {
  const spec = toDocument(draft)
  return (
    <Section title="Entry condition" prefix={['/entry', '/exit_conditions']} issues={issues}>
      <div role="radiogroup" aria-label="Entry condition" className={styles.row}>
        {KINDS.map(([kind, text]) => (
          <label key={kind}>
            <input
              type="radio"
              name="entry-kind"
              checked={draft.entryKind === kind}
              onChange={() => update(entryPatch(draft, kind))}
            />
            {text}
          </label>
        ))}
      </div>
      {draft.entryKind === 'momentum' && <p className={styles.note}>Each leg's momentum is set on its row in Legs.</p>}
      {draft.entryKind === 'overall_momentum' && (
        <div className={styles.row}>
          <Choose
            label="Combined premium moves"
            value={draft.overallMove}
            options={MOVES}
            onChange={(overallMove) => update({ overallMove })}
            path="/entry/move"
          />
          <Numeric
            label="By, ₹"
            value={draft.overallMoveRupees}
            onChange={(overallMoveRupees) => update({ overallMoveRupees })}
            path="/entry/value_paise"
          />
        </div>
      )}
      {draft.entryKind === 'range_breakout' && <BreakoutFields draft={draft} update={update} />}
      {draft.entryKind === 'condition' && <Condition draft={draft} update={update} spec={spec} />}
      <Exits draft={draft} update={update} spec={spec} />
    </Section>
  )
}
