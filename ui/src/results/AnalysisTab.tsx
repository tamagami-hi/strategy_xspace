import { Link } from '@tanstack/react-router'
import { useState } from 'react'
import { useMarketStatus } from '../api/queries/session'
import type { Applied, RunAnalysis, RunDetail } from '../api/types'
import { Choose } from '../builder/fields'
import styles from '../styles/results.module.css'
import { noAnalysisText } from './analysisStatus'
import { AnalysisView } from './AnalysisView'
import { RequestAnalysis } from './RequestAnalysis'

function analysesOf(detail: RunDetail, adjustment: string | null, applied: Applied | null): RunAnalysis[] {
  const listed = detail.analyses.filter((each) => each.adjustment_id === adjustment)
  const fresh = applied?.analysis_id
  if (adjustment === null || applied?.adjustment_id !== adjustment || !fresh || listed.length > 0) {
    return listed
  }
  return [{ analysis_id: fresh, adjustment_id: adjustment, kind: 'full', status: 'queued' }]
}

export function AnalysisTab({
  detail,
  view,
  applied,
  canRequest,
}: {
  detail: RunDetail
  view: string
  applied: Applied | null
  canRequest: boolean
}) {
  const [chosen, setChosen] = useState<string | null>(null)
  const market = useMarketStatus(true)
  const adjustment = view === 'base' ? null : view
  const listed = analysesOf(detail, adjustment, applied)
  const row = listed.find((each) => each.analysis_id === chosen) ?? listed.at(0)
  const told = applied?.adjustment_id === view ? applied.analysis_starts_after_ts : null
  const starts = told ?? market.data?.queued_work_starts_ts ?? null
  return (
    <section aria-label="Analysis" className={styles.trades}>
      <h3>Analysis</h3>
      {listed.length > 1 && (
        <div className={styles.controls}>
          <Choose
            label="Analysis"
            value={row?.analysis_id ?? ''}
            options={listed.map((each) => [each.analysis_id, `${each.kind}, ${each.status}`] as const)}
            onChange={setChosen}
          />
        </div>
      )}
      {row ? (
        <>
          <AnalysisView key={row.analysis_id} id={row.analysis_id} listed={row.status} starts={starts} canAgain={canRequest} />
          <div>
            <Link to="/analyses/$id" params={{ id: row.analysis_id }}>
              Open this analysis
            </Link>
          </div>
        </>
      ) : (
        <p className={styles.note}>{noAnalysisText('view')}</p>
      )}
      {canRequest && <RequestAnalysis run={detail.id} adjustment={adjustment} />}
    </section>
  )
}
