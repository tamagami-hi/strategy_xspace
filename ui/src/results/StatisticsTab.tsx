import { Link } from '@tanstack/react-router'
import { useState } from 'react'
import { useMarketStatus } from '../api/queries/session'
import type { Applied, RunDetail } from '../api/types'
import { Choose } from '../builder/fields'
import { Dialog } from '../components/Dialog'
import styles from '../styles/results.module.css'
import { noAnalysisText } from './analysisStatus'
import { AnalysisView } from './AnalysisView'
import { PLACED_CHARTS } from './placedCharts'
import { RequestAnalysis } from './RequestAnalysis'
import { isTrial, trialNotAnalysed } from './trialNotes'
import { analysesOf, firstShownOf } from './viewAnalyses'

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
  suite,
}: {
  detail: RunDetail
  view: string
  applied: Applied | null
  canRequest: boolean
  suite: string | null
}) {
  const [chosen, setChosen] = useState<string | null>(null)
  const market = useMarketStatus(true)
  const adjustment = view === 'base' ? null : view
  const listed = analysesOf(detail, adjustment, applied)
  const row = listed.find((each) => each.analysis_id === chosen) ?? firstShownOf(listed)
  const told = applied?.adjustment_id === view ? applied.analysis_starts_after_ts : null
  const starts = told ?? market.data?.queued_work_starts_ts ?? null
  return (
    <section aria-label="Analyses" className={styles.section}>
      <div className={styles.analysisBar}>
        <h2>Analyses of this view</h2>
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
          leaveOut={PLACED_CHARTS}
          itemsAbove={row.analysis_id === suite}
        />
      ) : (
        <p className={styles.note}>
          {isTrial(detail) ? trialNotAnalysed('analysis', canRequest) : noAnalysisText('view')}
        </p>
      )}
    </section>
  )
}
