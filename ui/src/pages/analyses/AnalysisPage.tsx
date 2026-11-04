import { Link, useParams } from '@tanstack/react-router'
import { useAnalysis } from '../../api/queries/analyses'
import type { AnalysisDetail } from '../../api/types/analyses'
import { AnalysisView } from '../../results/AnalysisView'
import styles from '../../styles/results.module.css'

function RunLink({ id }: { id: string }) {
  return (
    <Link to="/runs/$id" params={{ id }}>
      {id}
    </Link>
  )
}

function Subject({ detail: { subject_kind: kind, subject_ids: ids } }: { detail: AnalysisDetail }) {
  if (kind === 'compare') {
    return (
      <p className={styles.note}>
        Runs <RunLink id={ids[0]} /> and <RunLink id={ids[1]} />
      </p>
    )
  }
  return (
    <p className={styles.note}>
      {kind === 'sweep' ? 'Sweep ' : 'Run '}
      {ids.map((id) =>
        kind === 'sweep' ? (
          <Link key={id} to="/sweeps/$id" params={{ id }}>
            {id}
          </Link>
        ) : (
          <RunLink key={id} id={id} />
        ),
      )}
    </p>
  )
}

function viewText({ subject_kind: kind, adjustment_id: adjustment, seed }: AnalysisDetail) {
  const base = kind === 'compare' ? "Of each run's base view" : 'Of the base view'
  const view = adjustment === null ? base : 'Of an adjustment'
  return seed === null ? view : `${view}, seed ${seed}`
}

export function AnalysisPage() {
  const { id } = useParams({ from: '/signed/analyses/$id' })
  const analysis = useAnalysis(id)
  if (analysis.isPending) {
    return <p className={styles.note}>Reading the analysis…</p>
  }
  if (analysis.isError) {
    return (
      <p role="alert" className={styles.problem}>
        {analysis.error.message}
      </p>
    )
  }
  const detail = analysis.data
  return (
    <section aria-label="Analysis" className={styles.page}>
      <h2>Analysis: {detail.kind}</h2>
      <Subject detail={detail} />
      <p className={styles.note}>{viewText(detail)}</p>
      <AnalysisView id={id} listed={null} starts={null} canAgain={false} />
      {detail.tables.length > 0 && <p className={styles.note}>Tables: {detail.tables.join(', ')}</p>}
    </section>
  )
}
