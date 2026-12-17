import { HelpTip } from '../components/Tooltip'
import { UNKNOWN } from '../format/unknown'
import styles from '../styles/simulator.module.css'

export function tipOf(cause: string | null, basis: string | null = null): string | null {
  const parts = [cause === null ? null : `${UNKNOWN}: ${cause}`, basis].filter((part) => part !== null)
  return parts.length === 0 ? null : parts.join('; ')
}

interface PayoffFigureProps {
  label: string
  text: string
  tone?: string
  tip?: string | null
}

export function PayoffFigure({ label, text, tone, tip = null }: PayoffFigureProps) {
  return (
    <div role="group" aria-label={label} className={styles.figure}>
      <span className={styles.label}>
        {label}
        {tip !== null && <HelpTip about={label} text={tip} />}
      </span>
      <strong data-tone={tone} data-unknown={text === UNKNOWN}>
        {text}
      </strong>
    </div>
  )
}
