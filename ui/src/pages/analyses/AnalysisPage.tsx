import { Link, useParams } from '@tanstack/react-router'
import { useAnalysis } from '../../api/queries/analyses'
import type { AnalysisDetail } from '../../api/types/analyses'
import { AnalysisView } from '../../results/AnalysisView'
import styles from '../../styles/results.module.css'

function Subject({ detail }: { detail: AnalysisDetail }) {
  const sweep = detail.subject_kind === 'sweep'
  return (
    <p className={styles.note}>
      {sweep ? 'Sweep ' : 'Run '}
      {detail.subject_ids.map((id) => (
        <Link key={id} to={sweep ? '/sweeps/$id' : '/runs/$id'} params={{ id }}>
          {id}
        </Link>
      ))}
    </p>
  )
}

function viewText({ adjustment_id: adjustment, seed }: AnalysisDetail) {
  const view = adjustment === null ? 'Of the base view' : 'Of an adjustment'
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
