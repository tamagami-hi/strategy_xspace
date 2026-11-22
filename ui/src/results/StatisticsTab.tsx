import { Link } from '@tanstack/react-router'
import { useState } from 'react'
import { useMarketStatus } from '../api/queries/session'
import type { Applied, Metrics, RunAnalysis, RunDetail } from '../api/types'
import { Choose } from '../builder/fields'
import { Card } from '../components/Card'
import { Dialog } from '../components/Dialog'
import styles from '../styles/results.module.css'
import { noAnalysisText } from './analysisStatus'
import { AnalysisView } from './AnalysisView'
import { EDGE } from './categories'
import { RequestAnalysis } from './RequestAnalysis'
import { TileGrid } from './Tiles'
import { type TileBasis, metricTiles } from './tileViews'

function analysesOf(detail: RunDetail, adjustment: string | null, applied: Applied | null): RunAnalysis[] {
  const listed = detail.analyses.filter((each) => each.adjustment_id === adjustment)
  const fresh = applied?.analysis_id
  if (adjustment === null || applied?.adjustment_id !== adjustment || !fresh || listed.length > 0) {
    return listed
  }
  return [{ analysis_id: fresh, adjustment_id: adjustment, kind: 'full', status: 'queued' }]
}

function Another({ run, adjustment }: { run: string; adjustment: string | null }) {
  const [open, setOpen] = useState(false)
  return (
    <>
      <button type="button" onClick={() => setOpen(true)}>
        Another analysis
      </button>
      <Dialog title="Another analysis" open={open} onClose={() => setOpen(false)}>
        <RequestAnalysis run={run} adjustment={adjustment} />
      </Dialog>
    </>
  )
}

export function StatisticsTab({
  detail,
  view,
  applied,
  canRequest,
  metrics,
  basis,
}: {
  detail: RunDetail
  view: string
  applied: Applied | null
  canRequest: boolean
  metrics: Metrics | undefined
  basis: TileBasis
}) {
  const [chosen, setChosen] = useState<string | null>(null)
  const market = useMarketStatus(true)
  const adjustment = view === 'base' ? null : view
  const listed = analysesOf(detail, adjustment, applied)
  const row = listed.find((each) => each.analysis_id === chosen) ?? listed.at(0)
  const told = applied?.adjustment_id === view ? applied.analysis_starts_after_ts : null
  const starts = told ?? market.data?.queued_work_starts_ts ?? null
  return (
    <section aria-label="Statistics" className={styles.section}>
      {metrics && (
        <Card title="Is the edge real" description="Whether the mean day could be luck, from the metrics of this view.">
          <TileGrid label="Is the edge real" views={metricTiles(EDGE, metrics, basis)} />
        </Card>
      )}
      <div className={styles.analysisBar}>
        <h2>The worker's analysis</h2>
        {row && (
          <Link to="/analyses/$id" params={{ id: row.analysis_id }}>
            Open this analysis
          </Link>
        )}
        {canRequest && <Another run={detail.id} adjustment={adjustment} />}
      </div>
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
        <AnalysisView
          key={row.analysis_id}
          id={row.analysis_id}
          listed={row.status}
          starts={starts}
          canAgain={canRequest}
        />
      ) : (
        <p className={styles.note}>{noAnalysisText('view')}</p>
      )}
    </section>
  )
}
