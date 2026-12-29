import { type FormEvent, useId, useState } from 'react'
import type { AddedLine, WhatIfRefusedReason } from '../../api/types/whatif'
import { useKept } from '../../pages/shell/kept'
import styles from '../../styles/whatIfLines.module.css'
import { strikeText } from '../../format/strike'
import { type DraftField, type LineDraft, type LineSpan, type TargetBy, firstDraft, levelOf, lineOf, namedDays } from './added'
import { KINDS, type LineKind, MOVES, type NamedDay, ORDINARY, dayText, lineRefusedWords, moveWords } from './words'

interface FieldsProps {
  draft: LineDraft
  wrong: DraftField | null
  problem: string
  onDraft: (change: Partial<LineDraft>) => void
}

function invalid({ wrong, problem }: FieldsProps, field: DraftField) {
  return wrong === field ? { 'aria-invalid': true, 'aria-describedby': problem } : {}
}

function OrdinaryFields({ draft, onDraft }: FieldsProps) {
  return (
    <label>
      Which day
      <select value={draft.which} onChange={(event) => onDraft({ which: event.target.value })}>
        {ORDINARY.map(([which, words]) => (
          <option key={which} value={which}>
            {words}
          </option>
        ))}
      </select>
    </label>
  )
}

const BY: readonly (readonly [TargetBy, string])[] = [
  ['level', 'the level'],
  ['above', 'points above'],
  ['below', 'points below'],
]

function TargetFields({ index, ...props }: FieldsProps & { index: number | null }) {
  const { draft, onDraft } = props
  const by = draft.by ?? 'level'
  const reached = levelOf(draft, index)
  const takeBy = (next: TargetBy) => onDraft((next === 'level') === (by === 'level') ? { by: next } : { by: next, level: '' })
  return (
    <div className={styles.pair}>
      <label>
        Goes to
        <select value={by} onChange={(event) => takeBy(event.target.value as TargetBy)}>
          {BY.map(([each, words]) => (
            <option key={each} value={each}>
              {words}
            </option>
          ))}
        </select>
      </label>
      <label>
        {by === 'level' ? 'Reaches' : 'Points'}
        <input
          type="number"
          min={0}
          step={0.05}
          inputMode="decimal"
          value={draft.level}
          onChange={(event) => onDraft({ level: event.target.value })}
          {...invalid(props, 'level')}
        />
      </label>
      <label>
        By
        <input type="time" value={draft.at} onChange={(event) => onDraft({ at: event.target.value })} {...invalid(props, 'at')} />
      </label>
      {by !== 'level' && typeof reached === 'number' && <p className={styles.note}>{`That is ${strikeText(reached)}.`}</p>}
    </div>
  )
}

function MoveFields({ draft, onDraft }: FieldsProps) {
  return (
    <label>
      How far
      <select value={draft.percent} onChange={(event) => onDraft({ percent: event.target.value })}>
        {MOVES.map((percent) => (
          <option key={percent} value={percent}>
            {moveWords(percent)}
          </option>
        ))}
      </select>
    </label>
  )
}

function DayFields({ named, start, ...props }: FieldsProps & { named: readonly NamedDay[]; start: string }) {
  const { draft, onDraft } = props
  const { offered, kept } = namedDays(named, start)
  return (
    <>
      {offered.length === 0 ? (
        <p>No named day lies before this one.</p>
      ) : (
        <>
          <label>
            Which day
            <select value={draft.date} onChange={(event) => onDraft({ date: event.target.value })} {...invalid(props, 'date')}>
              <option value="">Choose a day</option>
              {offered.map(({ day, words }) => (
                <option key={day} value={day}>
                  {dayText(day)}, {words}
                </option>
              ))}
            </select>
          </label>
          <label className={styles.tick}>
            <input type="checkbox" checked={draft.sized} onChange={(event) => onDraft({ sized: event.target.checked })} />
            Sized to today by India VIX
          </label>
          <label className={styles.tick}>
            <input type="checkbox" checked={draft.gap} onChange={(event) => onDraft({ gap: event.target.checked })} />
            Its opening gap first
          </label>
        </>
      )}
      {kept.length > 0 && (
        <div className={styles.kept}>
          <p>Not offered</p>
          <ul aria-label="Not offered">
            {kept.map(({ day, words, why }) => (
              <li key={day}>
                {dayText(day)}, {words}: {why}
              </li>
            ))}
          </ul>
        </div>
      )}
    </>
  )
}

export function AddLine({
  span,
  named,
  isAdded,
  asking,
  refused,
  onLine,
}: {
  span: LineSpan
  named: readonly NamedDay[]
  isAdded: boolean
  asking: boolean
  refused: WhatIfRefusedReason | null
  onLine: (line: AddedLine) => void
}) {
  const problemId = useId()
  const [draft, setDraft] = useKept<LineDraft>(`whatif:${span.day}:line`, () => firstDraft(span))
  const [wrong, setWrong] = useState<{ problem: string; field: DraftField } | null>(null)
  const fields: FieldsProps = {
    draft,
    wrong: wrong?.field ?? null,
    problem: problemId,
    onDraft: (change) => {
      setWrong(null)
      setDraft((held) => ({ ...held, ...change }))
    },
  }
  const send = (event: FormEvent) => {
    event.preventDefault()
    if (asking) {
      return
    }
    const read = lineOf(draft, span)
    if ('line' in read) {
      setWrong(null)
      onLine(read.line)
    } else {
      setWrong(read)
    }
  }
  const said = wrong?.problem ?? lineRefusedWords(refused)
  return (
    <form className={styles.form} noValidate onSubmit={send}>
      <label>
        One more line
        <select value={draft.kind} onChange={(event) => fields.onDraft({ kind: event.target.value as LineKind })}>
          {KINDS.map(([kind, name]) => (
            <option key={kind} value={kind}>
              {name}
            </option>
          ))}
        </select>
      </label>
      {draft.kind === 'ordinary' && <OrdinaryFields {...fields} />}
      {draft.kind === 'target' && <TargetFields {...fields} index={span.index_paise} />}
      {draft.kind === 'move' && <MoveFields {...fields} />}
      {draft.kind === 'day' && <DayFields {...fields} named={named} start={span.day} />}
      <button type="submit" aria-disabled={asking}>
        {isAdded ? 'Replace the added line' : 'Add the line'}
      </button>
      {said !== null && (
        <p id={problemId} role="alert" className={styles.problem}>
          {said}
        </p>
      )}
    </form>
  )
}
