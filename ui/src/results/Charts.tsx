import type { DayRow } from '../api/types'
import '../charts/palette.css'
import styles from '../styles/results.module.css'

const WIDTH = 600
const HEIGHT = 160

export function segments(values: (number | null)[]) {
  const found: { at: number; value: number }[][] = []
  let current: { at: number; value: number }[] = []
  values.forEach((value, at) => {
    if (value === null) {
      if (current.length > 0) {
        found.push(current)
      }
      current = []
      return
    }
    current.push({ at, value })
  })
  if (current.length > 0) {
    found.push(current)
  }
  return found
}

export function underwater(values: (number | null)[]) {
  let peak = 0
  let known = true
  return values.map((value) => {
    if (value === null || !known) {
      known = false
      return null
    }
    peak = Math.max(peak, value)
    return value - peak
  })
}

function scale(values: (number | null)[]) {
  const known = values.filter((value): value is number => value !== null)
  const low = Math.min(0, ...known)
  const high = Math.max(0, ...known)
  const span = high - low || 1
  const step = values.length > 1 ? WIDTH / (values.length - 1) : 0
  return {
    x: (at: number) => at * step,
    y: (value: number) => HEIGHT - ((value - low) / span) * HEIGHT,
  }
}

export function LineChart({
  label,
  values,
  caption = true,
}: {
  label: string
  values: (number | null)[]
  caption?: boolean
}) {
  const { x, y } = scale(values)
  return (
    <figure className={styles.chart}>
      {caption && <figcaption>{label}</figcaption>}
      <svg viewBox={`0 0 ${WIDTH} ${HEIGHT}`} role="img" aria-label={label}>
        <line x1={0} x2={WIDTH} y1={y(0)} y2={y(0)} className={styles.axis} />
        {segments(values).map((segment) => (
          <polyline
            key={segment[0].at}
            className={styles.line}
            points={segment.map((point) => `${x(point.at)},${y(point.value)}`).join(' ')}
          />
        ))}
      </svg>
    </figure>
  )
}

type DailyBar = Pick<DayRow, 'date' | 'status' | 'trades' | 'net_pnl_paise'> & Partial<Pick<DayRow, 'kept'>>

export function DailyChart({ days, caption = true }: { days: DailyBar[]; caption?: boolean }) {
  const values = days.map((day) => day.net_pnl_paise)
  const { y } = scale(values)
  const width = WIDTH / Math.max(days.length, 1)
  return (
    <figure className={styles.chart}>
      {caption && <figcaption>Daily P&L</figcaption>}
      <svg viewBox={`0 0 ${WIDTH} ${HEIGHT}`} role="img" aria-label="Daily P&L">
        <line x1={0} x2={WIDTH} y1={y(0)} y2={y(0)} className={styles.axis} />
        {days.map((day, at) =>
          day.net_pnl_paise === null ? null : (
            <rect
              key={day.date}
              x={at * width + width * 0.1}
              width={width * 0.8}
              y={Math.min(y(day.net_pnl_paise), y(0))}
              height={Math.abs(y(day.net_pnl_paise) - y(0))}
              className={day.kept === false ? styles.removed : day.net_pnl_paise < 0 ? styles.loss : styles.gain}
            >
              <title>{`${day.date}: ${day.net_pnl_paise} paise`}</title>
            </rect>
          ),
        )}
      </svg>
    </figure>
  )
}
