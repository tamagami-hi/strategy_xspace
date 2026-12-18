import type { ReactNode } from 'react'
import { useAnalysis, useRequestAnalysis } from '../api/queries/analyses'
import { useMarketStatus } from '../api/queries/session'
import type { Applied, RunAnalysis, RunDetail } from '../api/types'
import type { Unknowns } from '../api/types/unknowns'
import { PlotlyFigure } from '../charts/PlotlyFigure'
import { Card } from '../components/Card'
import { causesOf } from '../format/causes'
import { Problems } from '../pages/admin/Problems'
import styles from '../styles/results.module.css'
import { drawnName, figureLine, figureTitle, shownIn } from './analysisLabels'
import { requestedText, unfinishedText } from './analysisStatus'
import { FigureBody } from './AnalysisView'
import { isTrial, trialNotAnalysed } from './trialNotes'
import { analysesOf, newestOf } from './viewAnalyses'

const CHARTS_SUITE = 'full'

export interface ViewCharts {
  run: string
  adjustment: string | null
  suite: RunAnalysis | null
  starts: number | null
  owner: boolean
  unknown: Unknowns | undefined
  trial: boolean
}

export function useViewCharts(
  detail: RunDetail,
  view: string,
  applied: Applied | null,
  owner: boolean,
  unknown: Unknowns | undefined,
): ViewCharts {
  const adjustment = view === 'base' ? null : view
  const suite = newestOf(analysesOf(detail, adjustment, applied).filter((each) => each.kind === CHARTS_SUITE))
  const market = useMarketStatus(true)
  const told = applied?.adjustment_id === view ? applied.analysis_starts_after_ts : null
  const starts = told ?? market.data?.queued_work_starts_ts ?? null
  return { run: detail.id, adjustment, suite, starts, owner, unknown, trial: isTrial(detail) }
}

export function ChartCard({ title, line, children }: { title: string; line: string | null; children: ReactNode }) {
  return (
    <Card title={title} description={line} level={3}>
      {children}
    </Card>
  )
}

function RequestCharts({ charts }: { charts: ViewCharts }) {
  const request = useRequestAnalysis()
  const ask = () =>
    request.mutate({
      subject_kind: 'run',
      subject_ids: [charts.run],
      kind: CHARTS_SUITE,
      parameters: {},
      ...(charts.adjustment === null ? {} : { adjustment_id: charts.adjustment }),
    })
  if (request.data) {
    return <p className={styles.note}>{requestedText(request.data.starts_after_ts)}</p>
  }
  return (
    <>
      <div>
        <button type="button" disabled={request.isPending} onClick={ask}>
          Request the charts analysis
        </button>
      </div>
      <Problems error={request.error} />
    </>
  )
}

function NotDrawn({ charts }: { charts: ViewCharts }) {
  return (
    <>
      <p className={styles.note}>
        {charts.trial ? trialNotAnalysed('full analysis', charts.owner) : 'Not drawn yet: the full analysis of this view draws it.'}
      </p>
      {charts.owner && <RequestCharts charts={charts} />}
    </>
  )
}

function notDrawnText(unknown: Unknowns | undefined) {
  const cause = causesOf(unknown, 'net_pnl')
  return cause === null ? 'The analysis of this view drew no such chart.' : `Not drawn: ${cause}`
}

function FromSuite({
  charts,
  suite,
  name,
  fallback,
}: {
  charts: ViewCharts
  suite: RunAnalysis
  name: string
  fallback?: ReactNode
}) {
  const analysis = useAnalysis(suite.analysis_id)
  const status = analysis.data?.status ?? suite.status
  if (analysis.isPending && suite.status === 'done') {
    return <PlotlyFigure label={figureTitle(name)} figure={undefined} />
  }
  if (analysis.data?.status === 'done' && analysis.data.figures.includes(name)) {
    return <FigureBody id={suite.analysis_id} name={name} />
  }
  if (fallback !== undefined) {
    return fallback
  }
  const waiting = unfinishedText(status, analysis.data?.starts_after_ts ?? charts.starts)
  if (waiting !== null) {
    return <p className={styles.note}>Drawn by the analysis of this view: {waiting}</p>
  }
  return status === 'done' ? (
    <p className={styles.note}>{notDrawnText(charts.unknown)}</p>
  ) : (
    <NotDrawn charts={charts} />
  )
}

export function WorkerFigure({ charts, name, fallback }: { charts: ViewCharts; name: string; fallback?: ReactNode }) {
  if (charts.suite === null) {
    return fallback ?? <NotDrawn charts={charts} />
  }
  return <FromSuite charts={charts} suite={charts.suite} name={name} fallback={fallback} />
}

function NamedCard({ charts, name }: { charts: ViewCharts; name: string }) {
  return (
    <ChartCard title={figureTitle(name)} line={figureLine(name)}>
      <WorkerFigure charts={charts} name={name} />
    </ChartCard>
  )
}

function SuiteCard({ charts, suite, name }: { charts: ViewCharts; suite: RunAnalysis; name: string }) {
  const analysis = useAnalysis(suite.analysis_id)
  const figures = analysis.data?.figures ?? []
  const drawn = drawnName(name, figures)
  return shownIn(drawn, figures) ? <NamedCard charts={charts} name={drawn} /> : null
}

export function WorkerChart({ charts, name }: { charts: ViewCharts; name: string }) {
  if (charts.suite === null) {
    const drawn = drawnName(name, [])
    return shownIn(drawn, []) ? <NamedCard charts={charts} name={drawn} /> : null
  }
  return <SuiteCard charts={charts} suite={charts.suite} name={name} />
}
