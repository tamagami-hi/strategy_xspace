import { useQueries } from '@tanstack/react-query'
import { Link, useParams } from '@tanstack/react-router'
import { getJson } from '../../api/client'
import { useAnalysis, useReport } from '../../api/queries/analyses'
import { isFirstRead } from '../../api/queries/firstRead'
import { useMetrics, useRun } from '../../api/queries/results'
import { useSweep } from '../../api/queries/sweeps'
import type { AnalysisDetail } from '../../api/types/analyses'
import { PendingHeader } from '../../components/PendingHeader'
import { ReadFailure } from '../../components/ReadFailure'
import { linesOf } from '../../format/causes'
import { AnalysisTables } from '../../results/AnalysisTables'
import { AnalysisView } from '../../results/AnalysisView'
import styles from '../../styles/results.module.css'
import { PageHeader } from '../shell/PageHeader'
import { kindName } from './kindNames'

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
      title={`Analysis: ${kindName(detail.kind)}`}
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

function viewText({ subject_kind: kind, adjustment_id: adjustment }: AnalysisDetail) {
  const base = kind === 'compare' ? "Of each run's base view" : 'Of the base view'
  return adjustment === null ? base : 'Of an adjustment'
}

function useViewMetrics(detail: AnalysisDetail | undefined) {
  const done = detail?.subject_kind === 'run' && detail.status === 'done'
  return useMetrics(detail?.subject_ids[0] ?? '', detail?.adjustment_id ?? 'base', done)
}

function UnknownView({ metrics }: { metrics: ReturnType<typeof useViewMetrics> }) {
  const causes = metrics.data?.unknown?.causes ?? []
  return (
    <>
      <ReadFailure what="The run's metrics" query={metrics} />
      {causes.length > 0 && (
        <p className={styles.note}>Unknown in this view, with every number that needs it: {linesOf(causes)}</p>
      )}
    </>
  )
}

export function AnalysisPage() {
  const { id } = useParams({ from: '/signed/analyses/$id' })
  const analysis = useAnalysis(id)
  const report = useReport(id, analysis.data?.status === 'done')
  const metrics = useViewMetrics(analysis.data)
  if (analysis.isPending || isFirstRead(report) || isFirstRead(metrics)) {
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
      <UnknownView metrics={metrics} />
      <AnalysisView id={id} listed={null} starts={null} canAgain={false} />
      <AnalysisTables id={id} names={detail.tables} />
    </section>
  )
}
