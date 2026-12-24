import { useQueries } from '@tanstack/react-query'
import { Link, useNavigate, useParams } from '@tanstack/react-router'
import { useState } from 'react'
import { getJson } from '../../api/client'
import { isGone } from '../../api/gone'
import { useMe } from '../../api/queries/admin'
import { useAnalysis, useReport } from '../../api/queries/analyses'
import { isFirstRead } from '../../api/queries/firstRead'
import { useMetrics, useRun } from '../../api/queries/results'
import { useSweep } from '../../api/queries/sweeps'
import type { AnalysisDetail } from '../../api/types/analyses'
import type { Sweep } from '../../api/types/sweeps'
import { Gone } from '../../components/Gone'
import { RemoveButton } from '../../components/RemoveButton'
import { PendingHeader } from '../../components/PendingHeader'
import { ReadFailure } from '../../components/ReadFailure'
import { linesOf } from '../../format/causes'
import { AnalysisTables } from '../../results/AnalysisTables'
import { AnalysisView } from '../../results/AnalysisView'
import styles from '../../styles/results.module.css'
import { PageHeader } from '../shell/PageHeader'
import { sweepName } from '../sweeps/sweepName'
import { kindName } from './kindNames'
import { RemoveAnalysis, whyKept } from './RemoveAnalysis'
import { REMOVED } from './subjectNames'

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
  const named = sweep.data && sweepName(sweep.data)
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

type Subject = Pick<Sweep, 'owner' | 'run_fields' | 'strategy'> & { name?: string; shared_by?: string | null }

function useSubjects({ subject_kind: kind, subject_ids: ids }: AnalysisDetail) {
  const kept = kind === 'sweep' ? 'sweeps' : 'runs'
  return useQueries({
    queries: ids.map((id) => ({ queryKey: [kept, id], queryFn: () => getJson<Subject>(`/api/v1/${kept}/${id}`) })),
    combine: (subjects) => ({
      read: subjects.every((subject) => !isFirstRead(subject)),
      owners: subjects.map(({ data }) => (data?.shared_by ? null : data?.owner?.username)),
      names: subjects.map(({ data }) => (data === undefined ? REMOVED[kind === 'sweep' ? 'sweep' : 'run'] : (data.name ?? sweepName(data)))),
    }),
  })
}

function OwnerActions({ detail, of }: { detail: AnalysisDetail; of: string }) {
  const [removing, setRemoving] = useState(false)
  const navigate = useNavigate()
  return (
    <>
      <RemoveButton name="this analysis" onAsk={() => setRemoving(true)} blocked={whyKept(detail)} />
      {removing && (
        <RemoveAnalysis
          analysis={detail}
          of={of}
          onClose={() => setRemoving(false)}
          onRemoved={() => navigate({ to: '/analyses' })}
        />
      )}
    </>
  )
}

function Header({ detail }: { detail: AnalysisDetail }) {
  const { read, owners, names } = useSubjects(detail)
  const me = useMe().data?.user.username
  const mine = me !== undefined && owners.every((owner) => owner === me)
  if (!read) {
    return <PendingHeader title="Reading the analysis…" meta actions />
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
      actions={mine && <OwnerActions detail={detail} of={names.join(' and ')} />}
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
  if (isGone(analysis.error)) {
    return <Gone what="analysis" />
  }
  if (analysis.isPending || isFirstRead(report) || isFirstRead(metrics)) {
    return <PendingHeader title="Reading the analysis…" meta actions />
  }
  if (analysis.data === undefined) {
    return (
      <p role="alert" className={styles.problem}>
        {analysis.error.message}
      </p>
    )
  }
  const detail = analysis.data
  const leftOut = report.data?.scope?.left_out
  return (
    <section aria-label="Analysis" className={styles.page}>
      <Header detail={detail} />
      {leftOut && <p className={styles.note}>{leftOut}</p>}
      <UnknownView metrics={metrics} />
      <AnalysisView id={id} listed={null} starts={null} canAgain={false} />
      <AnalysisTables id={id} names={detail.tables} />
    </section>
  )
}
