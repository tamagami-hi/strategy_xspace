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
  const before = at.x > at.width / 2
  const aside = (before ? at.width - at.x : at.x) / rem
  return (
    <div className={styles.tipRoom} style={{ top: `${at.y / rem}rem` }}>
      <span style={{ flexBasis: `calc(${aside}rem + var(--space-snug))` }} />
      <div
        role="tooltip"
        className={styles.fillTip}
        data-across={before ? 'before' : 'after'}
        data-down={at.y > at.height / 2 ? 'above' : 'below'}
      >
        {at.lines.map((line, place) => (
          <div key={place}>{line}</div>
        ))}
      </div>
    </div>
  )
}
