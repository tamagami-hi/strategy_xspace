import { Link } from '@tanstack/react-router'
import type { ReactNode } from 'react'
import { useMe } from '../../api/queries/admin'
import { useAnalysisList } from '../../api/queries/analysisList'
import { ACTIVE } from '../../api/queries/runs'
import type { AnalysisListItem, AnalysisSubject } from '../../api/types/analysisList'
import { type ListFilter, ListView } from '../../components/ListView'
import { ReadFailure } from '../../components/ReadFailure'
import type { Column } from '../../components/VirtualTable'
import { istDateTime } from '../../format/time'
import styles from '../../styles/runs.module.css'
import { PageHeader } from '../shell/PageHeader'
import { kindTitle } from './kindNames'

const REMOVED = { run: 'a run since removed', sweep: 'a sweep since removed' }
const EMPTY = 'No analysis yet. Each run and sweep gets one once it is done, and a result asks for more.'

function subjectLink(kind: AnalysisListItem['subject_kind'], subject: AnalysisSubject) {
  if (subject.name === null) {
    return <span key={subject.id}>{kind === 'sweep' ? REMOVED.sweep : REMOVED.run}</span>
  }
  return kind === 'sweep' ? (
    <Link key={subject.id} to="/sweeps/$id" params={{ id: subject.id }}>
      {subject.name}
    </Link>
  ) : (
    <Link key={subject.id} to="/runs/$id" params={{ id: subject.id }}>
      {subject.name}
    </Link>
  )
}

function Subject({ analysis: { subject_kind: kind, subjects } }: { analysis: AnalysisListItem }) {
  const links = subjects.map((subject) => subjectLink(kind, subject))
  if (kind === 'compare') {
    const joined = links.flatMap((link, at): ReactNode[] => (at === 0 ? [link] : [' and ', link]))
    return <span>Runs {joined}</span>
  }
  return (
    <span>
      {kind === 'sweep' ? 'Sweep ' : 'Run '}
      {links}
    </span>
  )
}

function viewText({ subject_kind: kind, adjustment_id: adjustment }: AnalysisListItem) {
  if (kind === 'compare') {
    return "each run's base view"
  }
  return adjustment === null ? 'the base view' : 'an adjustment'
}

function subjectWords({ subject_kind: kind, subjects }: AnalysisListItem) {
  return subjects.map((subject) => subject.name ?? (kind === 'sweep' ? REMOVED.sweep : REMOVED.run)).join(' ')
}

function columns(me: string | undefined): Column<AnalysisListItem>[] {
  return [
    {
      key: 'kind',
      header: 'Analysis',
      cell: (analysis) => (
        <Link to="/analyses/$id" params={{ id: analysis.id }}>
          {kindTitle(analysis.kind)}
        </Link>
      ),
    },
    { key: 'of', header: 'Of', cell: (analysis) => <Subject analysis={analysis} /> },
    { key: 'view', header: 'View', cell: viewText },
    { key: 'status', header: 'Status', cell: (analysis) => analysis.status },
    { key: 'asked', header: 'Asked for', cell: (analysis) => istDateTime(analysis.created_ts) },
    {
      key: 'finished',
      header: 'Finished',
      cell: (analysis) => (analysis.finished_ts === null ? 'not finished' : istDateTime(analysis.finished_ts)),
    },
    {
      key: 'from',
      header: 'From',
      cell: (analysis) => (analysis.owner.username === me ? 'you' : `shared by ${analysis.owner.username}`),
    },
  ]
}

function filters(me: string | undefined): readonly ListFilter<AnalysisListItem>[] {
  return [
    { name: 'Finished', keeps: (analysis) => analysis.status === 'done' },
    { name: 'Running or queued', keeps: (analysis) => ACTIVE.includes(analysis.status) },
    { name: 'Failed', keeps: (analysis) => analysis.status === 'failed' || analysis.status === 'cancelled' },
    { name: 'Shared with you', keeps: (analysis) => analysis.owner.username !== me },
  ]
}

export function AnalysisListPage() {
  const analyses = useAnalysisList()
  const me = useMe().data?.user.username
  return (
    <section className={styles.page} aria-label="Analyses">
      <PageHeader title="Analyses" meta={<span>Newest first: yours, and those of the runs shared with you</span>} />
      <ReadFailure what="The analyses" query={analyses} />
      <ListView
        label="Analyses"
        columns={columns(me)}
        rows={analyses.data ?? []}
        rowKey={(analysis) => analysis.id}
        searchText={(analysis) => `${kindTitle(analysis.kind)} ${subjectWords(analysis)} ${analysis.status}`}
        filters={filters(me)}
        empty={analyses.isPending ? 'Reading the analyses…' : EMPTY}
      />
    </section>
  )
}
