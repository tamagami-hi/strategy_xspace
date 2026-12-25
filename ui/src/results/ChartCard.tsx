import type { ReactNode } from 'react'
import { useRequestAnalysis } from '../api/queries/analyses'
import { useMarketStatus } from '../api/queries/session'
import type { Applied, RunAnalysis, RunDetail } from '../api/types'
import type { Unknowns } from '../api/types/unknowns'
import { Card } from '../components/Card'
import { Problems } from '../pages/admin/Problems'
import styles from '../styles/results.module.css'
import { requestedText } from './analysisStatus'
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

export function NotDrawn({ charts }: { charts: ViewCharts }) {
  return (
    <>
      <p className={styles.note}>
        {charts.trial ? trialNotAnalysed('full analysis', charts.owner) : 'Not drawn yet: the full analysis of this view draws it.'}
      </p>
      {charts.owner && <RequestCharts charts={charts} />}
    </>
  )
}
