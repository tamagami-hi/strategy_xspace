import type { Range } from '../../api/queries/strategies'
import type { PlanRow } from '../../api/types'
import { chargesNothing, coverText, nothingText, uncovered } from './planCover'
import { SetupWarning } from './SetupSection'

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
  if (name === undefined || range === null) {
    return null
  }
  return (
    <>
      {gaps.length > 0 && <SetupWarning>{coverText(name, gaps, range)}</SetupWarning>}
      {chargesNothing(plans, chosen, kinds, range).map((nothing) => (
        <SetupWarning key={nothing.kind}>{nothingText(name, nothing)}</SetupWarning>
      ))}
    </>
  )
}
