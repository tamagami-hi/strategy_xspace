import { useId } from 'react'
import type { WhatIfLineName } from '../api/types/whatif'
import styles from '../styles/whatIfWhy.module.css'
import { LINE_NAMES } from './greekMeasures'
import { LineSample } from './lines/LineSample'

export type ReadOn = WhatIfLineName | 'live'

const NAMES: Record<ReadOn, string> = { ...LINE_NAMES, live: 'Live' }

export function LineChoice<On extends ReadOn>({ line, offered, onLine }: { line: On; offered: readonly On[]; onLine: (line: On) => void }) {
  const group = useId()
  return (
    <div role="radiogroup" aria-label="Read on the line" className={styles.lines}>
      {offered.map((each) => (
        <label key={each} data-chosen={each === line}>
          <input type="radio" name={group} checked={each === line} onChange={() => onLine(each)} />
          <LineSample name={each === 'live' ? 'real' : each} />
          {NAMES[each]}
        </label>
      ))}
    </div>
  )
}
