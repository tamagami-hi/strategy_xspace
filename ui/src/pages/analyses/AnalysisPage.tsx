import { Link, useParams } from '@tanstack/react-router'
import { useAnalysis } from '../../api/queries/analyses'
import type { AnalysisDetail } from '../../api/types/analyses'
import { AnalysisView } from '../../results/AnalysisView'
import styles from '../../styles/results.module.css'
import { PageHeader } from '../shell/PageHeader'

const KIND_NAMES: Record<string, string> = {
  full: 'the full suite',
  validation: 'validation',
  monte_carlo: 'Monte Carlo',
  regimes: 'regimes',
  attribution: 'P&L attribution',
  smile: 'the smile',
}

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
      <span>
        Runs <RunLink id={ids[0]} /> and <RunLink id={ids[1]} />
      </span>
    )
  }
  return (
    <span>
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
    </span>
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
      <PageHeader
        title={`Analysis: ${KIND_NAMES[detail.kind] ?? detail.kind}`}
        meta={
          <>
            <Subject detail={detail} />
            <span>{viewText(detail)}</span>
            <span>{detail.status}</span>
          </>
        }
      />
      <AnalysisView id={id} listed={null} starts={null} canAgain={false} />
      {detail.tables.length > 0 && <p className={styles.note}>Tables: {detail.tables.join(', ')}</p>}
    </section>
  )
}
