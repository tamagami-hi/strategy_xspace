import { useQueries } from '@tanstack/react-query'
import { Link, useParams } from '@tanstack/react-router'
import { getJson } from '../../api/client'
import { useAnalysis, useReport } from '../../api/queries/analyses'
import { isFirstRead } from '../../api/queries/firstRead'
import { useRun } from '../../api/queries/results'
import { useSweep } from '../../api/queries/sweeps'
import type { AnalysisDetail } from '../../api/types/analyses'
import { PendingHeader } from '../../components/PendingHeader'
import { ReadAgain } from '../../components/ReadAgain'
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
  const run = useRun(id)
  return (
    <Link to="/runs/$id" params={{ id }}>
      {run.data?.name ?? (run.error ? 'a run since removed' : 'the run')}
    </Link>
  )
}

function SweepLink({ id }: { id: string }) {
  const sweep = useSweep(id)
  const named = sweep.data && (sweep.data.run_fields?.name || `${sweep.data.strategy.name}, version ${sweep.data.strategy.version}`)
  return (
    <Link to="/sweeps/$id" params={{ id }}>
      {named ?? (sweep.error ? 'a sweep since removed' : 'the sweep')}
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
          <SweepLink key={id} id={id} />
        ) : (
          <RunLink key={id} id={id} />
        ),
      )}
    </span>
  )
}

function useSubjectsRead({ subject_kind: kind, subject_ids: ids }: AnalysisDetail) {
  const kept = kind === 'sweep' ? 'sweeps' : 'runs'
  return useQueries({
    queries: ids.map((id) => ({ queryKey: [kept, id], queryFn: () => getJson<unknown>(`/api/v1/${kept}/${id}`) })),
    combine: (subjects) => subjects.every((subject) => !isFirstRead(subject)),
  })
}

function Header({ detail }: { detail: AnalysisDetail }) {
  const read = useSubjectsRead(detail)
  if (!read) {
    return <PendingHeader title="Reading the analysis…" meta />
  }
  return (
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
  const report = useReport(id, analysis.data?.status === 'done')
  if (analysis.isPending || isFirstRead(report)) {
    return <PendingHeader title="Reading the analysis…" meta />
  }
  if (analysis.data === undefined) {
    return (
      <p role="alert" className={styles.problem}>
        {analysis.error.message}
      </p>
    )
  }
  const detail = analysis.data
  return (
    <section aria-label="Analysis" className={styles.page}>
      <Header detail={detail} />
      <ReadAgain what="The analysis" query={analysis} />
      <AnalysisView id={id} listed={null} starts={null} canAgain={false} />
      {detail.tables.length > 0 && <p className={styles.note}>Tables: {detail.tables.join(', ')}</p>}
    </section>
  )
}
