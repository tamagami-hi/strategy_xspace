import { Link, useNavigate } from '@tanstack/react-router'
import type { ReactNode } from 'react'
import { useMe } from '../../api/queries/admin'
import { useAnalysisList } from '../../api/queries/analysisList'
import { ACTIVE } from '../../api/queries/runs'
import type { AnalysisListItem, AnalysisSubject } from '../../api/types/analysisList'
import { type ListFilter, ListView } from '../../components/ListView'
import { Menu } from '../../components/Menu'
import { RemoveButton } from '../../components/RemoveButton'
import { ReadFailure } from '../../components/ReadFailure'
import type { Column } from '../../components/VirtualTable'
import { MoreIcon } from '../../components/icons'
import { useAskedRow } from '../../components/useAskedRow'
import { istDateTime } from '../../format/time'
import components from '../../styles/components.module.css'
import styles from '../../styles/runs.module.css'
import { PageHeader } from '../shell/PageHeader'
import { kindTitle } from './kindNames'
import { RemoveAnalysis, whyKept } from './RemoveAnalysis'
import { REMOVED, subjectNames } from './subjectNames'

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

function RowActions({ analysis, onRemove }: { analysis: AnalysisListItem; onRemove: () => void }) {
  const navigate = useNavigate()
  const name = `${kindTitle(analysis.kind)} of ${subjectNames(analysis)}`
  return (
    <span className={components.rowActions}>
      <RemoveButton row name={name} onAsk={onRemove} blocked={whyKept(analysis)} />
      <Menu
        label={`Actions for ${name}`}
        button={<MoreIcon />}
        items={[
          {
            label: 'Open the analysis',
            onSelect: () => void navigate({ to: '/analyses/$id', params: { id: analysis.id } }),
          },
        ]}
      />
    </span>
  )
}

function columns(me: string | undefined, remove: (analysis: AnalysisListItem) => void): Column<AnalysisListItem>[] {
  return [
    {
      key: 'kind',
      header: 'Analysis',
      rem: 9.5,
      text: 'line',
      cell: (analysis) => (
        <Link to="/analyses/$id" params={{ id: analysis.id }}>
          {kindTitle(analysis.kind)}
        </Link>
      ),
    },
    { key: 'of', header: 'Of', rem: 15, text: 'wrap', cell: (analysis) => <Subject analysis={analysis} /> },
    { key: 'view', header: 'View', rem: 9, text: 'line', cell: viewText },
    { key: 'status', header: 'Status', rem: 6.5, text: 'line', cell: (analysis) => analysis.status },
    { key: 'asked', header: 'Asked for', rem: 10, cell: (analysis) => istDateTime(analysis.created_ts) },
    {
      key: 'finished',
      header: 'Finished',
      rem: 10,
      cell: (analysis) => (analysis.finished_ts === null ? 'not finished' : istDateTime(analysis.finished_ts)),
    },
    {
      key: 'from',
      header: 'From',
      rem: 8,
      text: 'line',
      cell: (analysis) => (analysis.owner.username === me ? 'you' : `shared by ${analysis.owner.username}`),
    },
    {
      key: 'actions',
      header: '',
      rem: 10,
      end: true,
      cell: (analysis) =>
        analysis.owner.username === me && <RowActions analysis={analysis} onRemove={() => remove(analysis)} />,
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
  const removing = useAskedRow(analyses.data ?? [], () => analyses.refetch())
  return (
    <section className={styles.page} aria-label="Analyses">
      <PageHeader title="Analyses" meta={<span>Newest first: yours, and those of the runs shared with you</span>} />
      <ReadFailure what="The analyses" query={analyses} />
      <ListView
        keep="list:analyses"
        label="Analyses"
        columns={columns(me, removing.ask)}
        rows={analyses.data ?? []}
        rowKey={(analysis) => analysis.id}
        searchText={(analysis) => `${kindTitle(analysis.kind)} ${subjectNames(analysis)} ${analysis.status}`}
        filters={filters(me)}
        empty={analyses.isPending ? 'Reading the analyses…' : EMPTY}
      />
      {removing.asked && (
        <RemoveAnalysis
          analysis={removing.asked}
          of={subjectNames(removing.asked)}
          onClose={removing.done}
          onRemoved={removing.done}
        />
      )}
    </section>
  )
}
