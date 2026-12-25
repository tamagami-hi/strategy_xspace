import type { GapDay } from '../api/types'
import { counted } from '../format/counts'
import { spanText } from '../format/duration'
import styles from '../styles/results.module.css'

export function gapsByDate(gaps: GapDay[] | null | undefined) {
  return new Map((gaps ?? []).map((gap) => [gap.date, gap.longest_gap_seconds]))
}

export function GapCrosses({ gaps, onOpen }: { gaps: GapDay[] | null | undefined; onOpen: () => void }) {
  if (!gaps || gaps.length === 0) {
    return null
  }
  const longest = Math.max(...gaps.map((gap) => gap.longest_gap_seconds))
  return (
    <p role="note" aria-label="Crossings across a gap" className={styles.note}>
      A crossing fired across an unknown sample on {counted(gaps.length, 'days')}, the longest gap {spanText(longest)}: each
      is marked in the list of days.{' '}
      <button type="button" data-variant="ghost" onClick={onOpen}>
        Open the days
      </button>
    </p>
  )
}
