import { useChartTheme } from '../../charts/chartTheme'
import styles from '../../styles/whatIfLines.module.css'
import { type LineName, type Look, lineLook } from '../charts/paint'

const WIDE_REM = 1.75
const TALL_REM = 0.25

export function LookSample({ look: { colour, rem, dash } }: { look: Look }) {
  const middle = TALL_REM / 2
  return (
    <svg aria-hidden viewBox={`0 0 ${WIDE_REM} ${TALL_REM}`} className={styles.sample}>
      <line x1={0} x2={WIDE_REM} y1={middle} y2={middle} stroke={colour} strokeWidth={rem} strokeDasharray={dash.join(' ')} />
    </svg>
  )
}

export function LineSample({ name }: { name: LineName }) {
  return <LookSample look={lineLook(name, useChartTheme())} />
}
