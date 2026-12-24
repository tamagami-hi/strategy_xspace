import type { EquityCurve, Thinned } from '../api/types'
import { counted, partOf } from '../format/counts'
import styles from '../styles/results.module.css'

function stepText({ steps_per_day: perDay = 1, days_per_step: days = 1 }: Thinned) {
  if (days > 1) {
    return `every ${counted(days, 'trading days')}`
  }
  return perDay > 1 ? `each of ${counted(perDay, 'steps')} a trading day` : 'each trading day'
}

export function ThinnedNote({
  curve,
  reading,
  onEvery,
}: {
  curve: EquityCurve | undefined
  reading: boolean
  onEvery: () => void
}) {
  if (!curve?.thinned) {
    return null
  }
  const { points, thinned } = curve
  return (
    <p className={styles.note}>
      <span>
        {`This curve is long, so ${partOf(points.length, thinned.points_total, 'points')} are drawn: the first, last, lowest and highest of ${stepText(thinned)}. Zooming in shows nothing finer.`}
      </span>{' '}
      <button type="button" data-variant="ghost" disabled={reading} onClick={onEvery}>
        {reading ? 'Reading every point…' : `Draw all ${counted(thinned.points_total, 'points')}`}
      </button>
    </p>
  )
}
