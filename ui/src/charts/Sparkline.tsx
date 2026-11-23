import { segments } from '../results/Charts'
import styles from '../styles/home.module.css'
import './palette.css'

const WIDTH = 100
const HEIGHT = 28

export function Sparkline({ label, values }: { label: string; values: (number | null)[] }) {
  const known = values.filter((value): value is number => value !== null)
  if (known.length < 2) {
    return <div className={styles.spark} aria-hidden="true" />
  }
  const low = Math.min(...known)
  const span = Math.max(...known) - low || 1
  const step = WIDTH / (values.length - 1)
  const y = (value: number) => HEIGHT - ((value - low) / span) * HEIGHT
  const last = known.at(-1) ?? 0
  return (
    <svg
      className={styles.spark}
      viewBox={`0 0 ${WIDTH} ${HEIGHT}`}
      preserveAspectRatio="none"
      role="img"
      aria-label={label}
      data-tone={last < (known.at(0) ?? 0) ? 'loss' : 'gain'}
    >
      {segments(values).map((segment) => (
        <polyline
          key={segment[0].at}
          points={segment.map((point) => `${point.at * step},${y(point.value)}`).join(' ')}
          vectorEffect="non-scaling-stroke"
        />
      ))}
    </svg>
  )
}
