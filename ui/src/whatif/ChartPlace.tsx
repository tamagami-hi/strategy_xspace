import type { ReactNode } from 'react'
import charts from '../styles/replayCharts.module.css'
import styles from '../styles/whatIfCharts.module.css'
import type { Nearby } from './useNearby'

export function ChartPlace({
  place,
  label,
  name,
  distance,
  near,
  watch,
  choices,
  actions,
  children,
}: {
  place: string
  label: string
  name: string
  distance?: string
  near: boolean
  watch: Nearby['watch']
  choices?: ReactNode
  actions?: ReactNode
  children: ReactNode
}) {
  return (
    <section ref={watch} tabIndex={-1} data-place={place} data-near={near} aria-label={label} className={`${charts.pane} ${styles.place}`}>
      <div className={`${charts.bar} ${styles.bar}`}>
        <h3 className={styles.name}>{name}</h3>
        {distance && <span className={styles.distance}>{distance}</span>}
        {near && choices}
        {actions && <div className={styles.actions}>{actions}</div>}
      </div>
      <div className={charts.frame}>{near && children}</div>
    </section>
  )
}
