import type { DayRow, DaysPage, Metrics, RunDetail } from '../api/types'
import styles from '../styles/results.module.css'
import { DaysNotRun } from './DaysNotRun'
import { GapCrosses } from './GapCrosses'
import { LeftOutCycles } from './LeftOutCycles'
import { LostDays } from './LostDays'
import { BROKERAGE_FLOOR, EXCL_BROKERAGE, SLIPPAGE_UNSET, UNVERIFIED } from './Tiles'
import { Unverified } from './Unverified'
import { DTE_NOT_APPLIED } from './ViewName'

const SAID_ELSEWHERE = [UNVERIFIED, DTE_NOT_APPLIED]
const PLAIN: Record<string, string> = {
  [EXCL_BROKERAGE]: 'Brokerage is not in any figure',
  [BROKERAGE_FLOOR]: 'Some of the brokerage is not known, so the charges are at least, and the profit at most, what is shown',
  [SLIPPAGE_UNSET]: 'No slippage percentage is set',
}

export function costNotes(labels: string[]) {
  const said = labels.filter((label) => !SAID_ELSEWHERE.includes(label)).map((label) => PLAIN[label] ?? label)
  return said.length === 0 ? null : `${said.join('. ')}.`
}

export function ViewNotes({
  metrics,
  days,
  daily,
  detail,
  onOpenDays,
}: {
  metrics: Metrics
  days: DayRow[] | undefined
  daily: DaysPage | undefined
  detail: RunDetail
  onOpenDays: () => void
}) {
  const costs = costNotes(metrics.labels)
  return (
    <>
      <Unverified
        metrics={metrics}
        rows={detail.job?.progress?.charge_rows ?? []}
        lots={detail.job?.progress?.lot_size_rows ?? []}
      />
      <LostDays days={days} />
      <DaysNotRun left={daily?.not_run} />
      <LeftOutCycles cycles={daily?.left_out_cycles} />
      <GapCrosses gaps={daily?.crosses_after_gaps} onOpen={onOpenDays} />
      {costs && <p className={styles.note}>{costs}</p>}
    </>
  )
}
