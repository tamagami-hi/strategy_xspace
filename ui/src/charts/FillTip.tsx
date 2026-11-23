import styles from '../styles/components.module.css'
import { rootFontPixels } from './figures'

export interface FillTipAt {
  x: number
  y: number
  width: number
  height: number
  lines: readonly string[]
}

export function FillTip({ at }: { at: FillTipAt }) {
  const rem = rootFontPixels()
  return (
    <div
      role="tooltip"
      className={styles.fillTip}
      data-across={at.x > at.width / 2 ? 'before' : 'after'}
      data-down={at.y > at.height / 2 ? 'above' : 'below'}
      style={{ left: `${at.x / rem}rem`, top: `${at.y / rem}rem` }}
    >
      {at.lines.map((line, place) => (
        <div key={place}>{line}</div>
      ))}
    </div>
  )
}
