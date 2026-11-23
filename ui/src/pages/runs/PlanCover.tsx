import type { Range } from '../../api/queries/strategies'
import type { PlanRow } from '../../api/types'
import styles from '../../styles/runs.module.css'
import { coverText, uncovered } from './planCover'

export function PlanCover({
  plans,
  chosen,
  kinds,
  range,
}: {
  plans: PlanRow[]
  chosen: string
  kinds: string[]
  range: Range | null
}) {
  const name = plans.find((row) => String(row.id) === chosen)?.name
  const gaps = uncovered(plans, chosen, kinds, range)
  if (name === undefined || range === null || gaps.length === 0) {
    return null
  }
  return (
    <p role="note" className={styles.warning}>
      {coverText(name, gaps, range)}
    </p>
  )
}
