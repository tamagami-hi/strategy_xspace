import type { Metrics } from '../api/types'
import { WarningIcon } from '../components/icons'
import styles from '../styles/results.module.css'

export const DTE_NOT_APPLIED = 'DTE filter not applied: an equity has no expiry'

export function ViewName({ name, metrics }: { name: string; metrics: Metrics | undefined }) {
  return (
    <div aria-label="The view shown" role="group" className={styles.viewName}>
      <p className={styles.view}>{name}</p>
      {metrics?.labels.includes(DTE_NOT_APPLIED) && (
        <p className={styles.viewWarning}>
          <WarningIcon />
          {DTE_NOT_APPLIED}
        </p>
      )}
    </div>
  )
}
