import type { Range } from '../../api/queries/strategies'
import layout from '../../styles/setup.module.css'
import { READING_DAYS } from './rangeNote'
import { type YearState, isSameRange, yearPicked, yearState } from './rangeYears'
import type { RangeDays } from './useRangeDays'

const PRESSED = { chosen: true, part: 'mixed', none: false } as const
const SIGNS: Record<YearState, string> = { chosen: '✓', part: '–', none: '' }
const NO_YEARS = 'No year to choose: the days held are not known.'

function Choice({ label, state, onPick }: { label: string; state: YearState; onPick: () => void }) {
  return (
    <button type="button" aria-pressed={PRESSED[state]} onClick={onPick}>
      <span aria-hidden="true" className={layout.yearSign}>
        {SIGNS[state]}
      </span>
      {label}
    </button>
  )
}

interface Props {
  days: RangeDays
  range: Range | null
  onYear: (range: Range) => void
  onAll?: (range: Range) => void
}

export function YearChoices({ days: { offered, waiting }, range, onYear, onAll }: Props) {
  return (
    <div className={layout.field}>
      <p className={layout.legend} aria-hidden="true">
        Years
      </p>
      <div role="group" aria-label="Years" className={layout.years}>
        {offered === null && <span className={layout.yearsNone}>{waiting ? READING_DAYS : NO_YEARS}</span>}
        {offered && onAll && (
          <Choice label="All" state={isSameRange(range, offered.all) ? 'chosen' : 'none'} onPick={() => onAll(offered.all)} />
        )}
        {offered?.years.map((year) => (
          <Choice key={year} label={year} state={yearState(range, offered, year)} onPick={() => onYear(yearPicked(range, offered, year))} />
        ))}
      </div>
    </div>
  )
}
