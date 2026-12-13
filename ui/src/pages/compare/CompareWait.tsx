import { isUnfinished, useRuns } from '../../api/queries/results'
import type { RunDetail } from '../../api/types'
import type { Comparison } from '../../api/types/analyses'
import { Card } from '../../components/Card'
import styles from '../../styles/results.module.css'

export function useFinished(ids: string[]) {
  const runs = useRuns(ids)
  const waiting = runs.flatMap((run) => (isUnfinished(run.data) && run.data !== undefined ? [run.data] : []))
  const settled = runs.every((run) => run.data !== undefined || run.isError)
  return { ready: settled && waiting.length === 0, waiting }
}

export function Waiting({ runs }: { runs: RunDetail[] }) {
  return (
    <>
      {runs.map((run) => (
        <p key={run.id} role="status" className={styles.note}>
          {`Waiting for ${run.name}: ${run.status}. The comparison is read once every run has finished.`}
        </p>
      ))}
    </>
  )
}

function daysText(days: string[]) {
  return `${days.length} ${days.length === 1 ? 'day' : 'days'}: ${days.join(', ')}`
}

export function OnlyIn({ comparison }: { comparison: Comparison }) {
  const named = comparison.runs.flatMap((run) => {
    const days = comparison.only_in?.[run.run_id] ?? []
    return days.length > 0 ? [{ id: run.run_id, name: run.name, days }] : []
  })
  if (named.length === 0) {
    return null
  }
  return (
    <Card title="Days only one run holds" description="Each run reads only its own data, so a day only one run's data holds is in that run's figures alone.">
      {named.map(({ id, name, days }) => (
        <p key={id} className={styles.note}>
          {`Only ${name}: ${daysText(days)}`}
        </p>
      ))}
    </Card>
  )
}
