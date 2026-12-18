import { useContext } from 'react'
import styles from '../styles/builder.module.css'
import { BreakoutFields } from './BreakoutFields'
import { type Draft, type EntryKind, type LegDraft, toDocument } from './draft'
import { ExpressionField } from './ExpressionField'
import { Choose, FieldContext, Numeric, SectionFor } from './fields'
import { OneAtATimeFields } from './OneAtATimeFields'
import { ExpressionHelp, SidesFields, blankSide } from './SidesFields'
import type { FormProps } from './TimingSection'

const KINDS: readonly (readonly [EntryKind, string])[] = [
  ['at_time', 'Immediate at the entry time'],
  ['momentum', 'Simple momentum on a leg'],
  ['overall_momentum', 'Overall momentum'],
  ['range_breakout', 'Range breakout'],
  ['condition', 'An expression'],
  ['condition_sides', 'Sides, each its own expression'],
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
  if (entryKind === 'condition_sides' && draft.sides.length === 0) {
    return { entryKind, entry: 'between', sides: [blankSide('side-1'), blankSide('side-2')] }
  }
  return { entryKind, entry: 'between' }
}

function Condition({ draft, update, spec }: Pick<FormProps, 'draft' | 'update'> & { spec: unknown }) {
  return (
    <>
      <ExpressionHelp />
      <ExpressionField label="Expression" value={draft.expr} onChange={(expr) => update({ expr })} spec={spec} path="/entry/expr" />
      <Numeric label="Entries a day, at most" value={draft.maxEntries} onChange={(maxEntries) => update({ maxEntries })} path="/entry/max_entries" />
      <p className={styles.note}>Fires when it turns true, never while its legs are open.</p>
    </>
  )
}

export function EntrySection({ draft, update, issues }: FormProps) {
  const spec = toDocument(draft)
  const { sectionIds } = useContext(FieldContext)
  return (
    <SectionFor of="entry" issues={issues}>
      <div role="radiogroup" aria-label="Entry condition" className={styles.row}>
        {KINDS.map(([kind, text]) => (
          <label key={kind}>
            <input
              type="radio"
              name={`${sectionIds}-entry-kind`}
              checked={draft.entryKind === kind}
              onChange={() => update(entryPatch(draft, kind))}
            />
            {text}
          </label>
        ))}
      </div>
      {draft.entryKind === 'at_time' && <OneAtATimeFields draft={draft} update={update} />}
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
      {draft.entryKind === 'condition_sides' && <SidesFields draft={draft} update={update} spec={spec} />}
    </SectionFor>
  )
}
