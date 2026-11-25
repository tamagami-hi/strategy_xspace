import type { FillModel } from '../api/types'
import { EXPLAINED, NO_DELAY } from '../pages/runs/FillDelayField'
import { type TouchChoice, delayOf, isTouch, touchAfter } from '../pages/runs/setup'
import styles from '../styles/replay.module.css'

export function DelayField({
  fillModel,
  fillDelay,
  onChange,
}: {
  fillModel: FillModel
  fillDelay: string
  onChange: (change: TouchChoice) => void
}) {
  const touch = isTouch(fillModel)
  const { problem } = delayOf({ fillModel, fillDelay })
  return (
    <label>
      Fill delay, seconds
      <input
        type="number"
        min={0}
        step={1}
        inputMode="numeric"
        title={touch ? EXPLAINED : NO_DELAY}
        value={touch ? fillDelay : '0'}
        disabled={!touch}
        onChange={(event) => onChange(touchAfter(event.target.value))}
      />
      {problem && <span className={styles.problem}>{problem}</span>}
    </label>
  )
}
