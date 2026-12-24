import type { NotRun } from '../api/types'
import { counted } from '../format/counts'
import { OTHER_DAYS } from '../pages/runs/dataGroups'
import styles from '../styles/results.module.css'

const BOXES: Partial<Record<NotRun['reason'], string>> = {
  only_candles: OTHER_DAYS.seconds,
  only_archive: OTHER_DAYS.minutes,
}

function leftText({ reason, detail, dates }: NotRun) {
  const [first, last] = [dates.at(0), dates.at(-1)]
  if (first === undefined) {
    return `Days this run left out: ${detail}.`
  }
  const [which, they] = dates.length === 1 ? [`${first} is`, 'it'] : [`${counted(dates.length, 'days')} from ${first} to ${last} are`, 'them']
  const box = BOXES[reason]
  return `${which} not in this run: ${detail}.${box ? ` To run ${they} too, tick “${box}” in run setup.` : ''}`
}

export function DaysNotRun({ left }: { left: NotRun[] | null | undefined }) {
  return (left ?? []).map((each) =>
    each.dates.length > 1 ? (
      <details key={each.reason} className={styles.note}>
        <summary>{leftText(each)}</summary>
        <p>{each.dates.join(', ')}</p>
      </details>
    ) : (
      <p key={each.reason} className={styles.note}>
        {leftText(each)}
      </p>
    ),
  )
}
