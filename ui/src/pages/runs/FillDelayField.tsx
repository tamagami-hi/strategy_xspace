import type { RunFillModel } from '../../api/types/runs'
import styles from '../../styles/runs.module.css'
import layout from '../../styles/setup.module.css'
import { type TouchChoice, delayOf, isTouch, touchAfter } from './setup'

export const EXPLAINED =
  'An order decided at one second fills at the bid or ask this many seconds later, or at the next captured second after that: 0 is the same second, 1 the next.'
export const NO_DELAY = 'A delay is a bid-or-ask model’s.'

export function FillDelayField({
  fillModel,
  fillDelay,
  onChange,
}: {
  fillModel: RunFillModel
  fillDelay: string
  onChange: (change: TouchChoice) => void
}) {
  const delay = delayOf({ fillModel, fillDelay })
  const touch = isTouch(fillModel)
  return (
    <div className={layout.field}>
      <label>
        Fill delay, seconds
        <input
          type="number"
          min={0}
          step={1}
          inputMode="numeric"
          value={touch ? fillDelay : '0'}
          disabled={!touch}
          onChange={(event) => onChange(touchAfter(event.target.value))}
        />
      </label>
      <p className={styles.note}>{touch ? EXPLAINED : NO_DELAY}</p>
      {delay.problem && <p className={styles.problem}>{delay.problem}</p>}
    </div>
  )
}
