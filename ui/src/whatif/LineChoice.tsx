import { useId } from 'react'
import type { WhatIfLineName } from '../api/types/whatif'
import styles from '../styles/whatIfWhy.module.css'
import { LINE_NAMES } from './greekMeasures'
import { LineSample } from './lines/LineSample'

interface LineChoiceProps {
  line: WhatIfLineName
  offered: readonly WhatIfLineName[]
  onLine: (line: WhatIfLineName) => void
}

export function LineChoice({ line, offered, onLine }: LineChoiceProps) {
  const group = useId()
  return (
    <div role="radiogroup" aria-label="Read on the line" className={styles.lines}>
      {offered.map((each) => (
        <label key={each} data-chosen={each === line}>
          <input type="radio" name={group} checked={each === line} onChange={() => onLine(each)} />
          <LineSample name={each} />
          {LINE_NAMES[each]}
        </label>
      ))}
    </div>
  )
}
