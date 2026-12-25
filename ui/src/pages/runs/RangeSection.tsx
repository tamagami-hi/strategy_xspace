import type { Range } from '../../api/queries/strategies'
import type { SetupSpec } from '../../api/types/runs'
import styles from '../../styles/runs.module.css'
import layout from '../../styles/setup.module.css'
import type { DataSides } from './dataGroups'
import { READING_DAYS, needsOf, startNote } from './rangeNote'
import { isSameRange } from './rangeYears'
import { underlyingOf } from './setup'
import { SetupSection } from './SetupSection'
import { SETUP_TITLES, setupId } from './setupSections'
import { SPECIAL_NOTE, SpecialSessionsField } from './SpecialSessionsField'
import type { useSetup } from './useSetup'
import { YearChoices } from './YearChoices'

function heldWords({ seconds, minutes }: DataSides) {
  return [...(seconds ? ['seconds data'] : []), ...(minutes ? ['minute candles'] : [])].join(' or ')
}

export function RangeSection({ setup, spec }: { setup: ReturnType<typeof useSetup>; spec: SetupSpec }) {
  const { form, onChange, range, data } = setup
  const { own, days, sides, waiting, byDefault } = setup.ranged
  const { name } = underlyingOf(spec)
  const chosen = (next: Range | null) => onChange({ range: next && { ...next, of: name }, ...(data && { data }) })
  const onAll = (all: Range) => chosen(isSameRange(all, byDefault) ? null : all)
  const beside = waiting ? { from: own?.from ?? null, to: own?.to ?? null } : { from: range?.from ?? '', to: range?.to ?? '' }
  const onDate = (date: Partial<Range>) => onChange({ range: { ...beside, ...date, of: name } })
  const note = waiting ? READING_DAYS : startNote({ ...days, name, needs: needsOf(spec), held: heldWords(sides), range, isOwn: own !== null })
  return (
    <SetupSection title={SETUP_TITLES.range} id={setupId('range')}>
      <YearChoices days={days} range={range} onYear={chosen} onAll={onAll} />
      <div className={layout.fields}>
        <label>
          From
          <input
            type="date"
            value={range?.from ?? ''}
            onChange={(event) => onDate({ from: event.target.value })}
          />
        </label>
        <label>
          To
          <input
            type="date"
            value={range?.to ?? ''}
            onChange={(event) => onDate({ to: event.target.value })}
          />
        </label>
      </div>
      <div className={layout.startNotes} aria-live="polite">
        <p className={layout.startNote}>{note}</p>
        {setup.locks.map((lock) => (
          <p key={lock} className={styles.problem}>
            {lock}
          </p>
        ))}
      </div>
      <div className={layout.fields}>
        <SpecialSessionsField value={form.specialSessions} onChange={(specialSessions) => onChange({ specialSessions })} />
      </div>
      <p className={styles.note}>{SPECIAL_NOTE}</p>
    </SetupSection>
  )
}
