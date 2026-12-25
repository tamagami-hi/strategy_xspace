import { useLayoutEffect, useRef, useState } from 'react'
import styles from '../styles/components.module.css'
import { rootFontPixels } from './figures'
import { TIP_LINES, tipLines } from './fillMarks'

const FROM_THE_POINTER_REM = 0.75

export interface FillTipAt {
  x: number
  y: number
  width: number
  height: number
  lines: readonly string[]
}

export function FillTip({ at }: { at: FillTipAt }) {
  const rem = rootFontPixels()
  const node = useRef<HTMLDivElement>(null)
  const [fitted, setFitted] = useState({ at, most: TIP_LINES })
  const most = fitted.at === at ? fitted.most : TIP_LINES
  useLayoutEffect(() => {
    const tall = (node.current?.offsetHeight ?? 0) + FROM_THE_POINTER_REM * rootFontPixels()
    if (most > 1 && tall > Math.max(at.y, at.height - at.y)) {
      setFitted({ at, most: most - 1 })
    }
  }, [at, most])
  const before = at.x > at.width / 2
  const aside = (before ? at.width - at.x : at.x) / rem
  return (
    <div className={styles.tipRoom} style={{ top: `${at.y / rem}rem` }}>
      <span style={{ flexBasis: `${aside + FROM_THE_POINTER_REM}rem` }} />
      <div
        ref={node}
        role="tooltip"
        className={styles.fillTip}
        data-across={before ? 'before' : 'after'}
        data-down={at.y > at.height / 2 ? 'above' : 'below'}
      >
        {tipLines(at.lines, most).map((line, place) => (
          <div key={place}>{line}</div>
        ))}
      </div>
    </div>
  )
}
