import type { Range } from '../../api/queries/strategies'
import type { SetupSpec } from '../../api/types/runs'
import styles from '../../styles/runs.module.css'
import layout from '../../styles/setup.module.css'
import { type DataSides, sidesRanged } from './dataGroups'
import { READING_DAYS, startNote } from './rangeNote'
import { defaultRange, isSameRange } from './rangeYears'
import { underlyingOf } from './setup'
import { SetupSection } from './SetupSection'
import { SETUP_TITLES, setupId } from './setupSections'
import { SPECIAL_NOTE, SpecialSessionsField } from './SpecialSessionsField'
import { useRangeDays } from './useRangeDays'
import type { useSetup } from './useSetup'
import { YearChoices } from './YearChoices'

function heldWords({ seconds, minutes }: DataSides) {
  return [...(seconds ? ['seconds data'] : []), ...(minutes ? ['minute candles'] : [])].join(' or ')
}

export function RangeSection({ setup, spec }: { setup: ReturnType<typeof useSetup>; spec: SetupSpec }) {
  const { form, onChange, range, archive, data } = setup
  const sides = sidesRanged(data, setup.hybrid)
  const days = useRangeDays({ spec, archive, sides, timeframe: setup.timeframe })
  const isOwn = form.range !== null
  const chosen = (next: Range | null) => onChange({ range: next, ...(data && { data }) })
  const onAll = (all: Range) => chosen(isSameRange(all, defaultRange(days.offered, days.weeklyStart, archive)) ? null : all)
  const note = !isOwn && days.waiting ? READING_DAYS : startNote({ ...days, name: underlyingOf(spec).name, held: heldWords(sides), range, isOwn })
  return (
    <SetupSection title={SETUP_TITLES.range} id={setupId('range')}>
      <YearChoices days={days} range={range} onYear={chosen} onAll={onAll} />
      <div className={layout.fields}>
        <label>
          From
          <input
            type="date"
            value={range?.from ?? ''}
            onChange={(event) => onChange({ range: { from: event.target.value, to: range?.to ?? '' } })}
          />
        </label>
        <label>
          To
          <input
            type="date"
            value={range?.to ?? ''}
            onChange={(event) => onChange({ range: { from: range?.from ?? '', to: event.target.value } })}
          />
        </label>
      </div>
      <p className={layout.startNote} aria-live="polite">
        {note}
      </p>
      <div className={layout.fields}>
        <SpecialSessionsField value={form.specialSessions} onChange={(specialSessions) => onChange({ specialSessions })} />
      </div>
      <p className={styles.note}>{SPECIAL_NOTE}</p>
    </SetupSection>
  )
}
