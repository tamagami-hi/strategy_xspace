import { Link } from '@tanstack/react-router'
import { useRequestAnalysis } from '../../api/queries/analyses'
import { useAccess, useRun } from '../../api/queries/results'
import type { RunDetail } from '../../api/types'
import { AnalysisView } from '../../results/AnalysisView'
import styles from '../../styles/results.module.css'
import { Problems } from '../admin/Problems'

const DONE = 'done'
const QUEUED = 'queued'

function named(run: RunDetail) {
  return `${run.name} (version ${run.strategy.version})`
}

function Comparison({ first, second }: { first: RunDetail; second: RunDetail }) {
  const request = useRequestAnalysis()
  const asked = request.data
  function ask() {
    request.mutate({ subject_kind: 'compare', subject_ids: [first.id, second.id], kind: 'full', parameters: {} })
  }
  return (
    <section aria-label="The Sharpe ratios compared" className={styles.trades}>
      <h3>The Sharpe ratios compared</h3>
      <p className={styles.note}>
        The daily Sharpe ratio of {named(first)} less that of {named(second)}, over the days they share, each under its
        base view whatever is chosen above.
      </p>
      {!asked && (
        <div>
          <button type="button" disabled={request.isPending} onClick={ask}>
            Compare their Sharpe ratios
          </button>
        </div>
      )}
      <Problems error={request.error} />
      {asked && (
        <>
          <AnalysisView id={asked.analysis_id} listed={QUEUED} starts={asked.starts_after_ts} canAgain onAgain={ask} />
          <div>
            <Link to="/analyses/$id" params={{ id: asked.analysis_id }}>
              Open this analysis
            </Link>
          </div>
        </>
      )}
    </section>
  )
}

function Owned({ first, second }: { first: RunDetail; second: RunDetail }) {
  const owned = [useAccess(first), useAccess(second)].every((access) => access === 'owner')
  return owned && first.status === DONE && second.status === DONE ? <Comparison first={first} second={second} /> : null
}

export function CompareSharpe({ first, second }: { first: string; second: string }) {
  const [one, other] = [useRun(first), useRun(second)]
  return one.data && other.data ? <Owned first={one.data} second={other.data} /> : null
}
