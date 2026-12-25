import { useAnalysis, useReport } from '../api/queries/analyses'
import type { RunAnalysis } from '../api/types'
import type { AnalysisItem, AnalysisReport } from '../api/types/analyses'
import { Card } from '../components/Card'
import { ReadFailure } from '../components/ReadFailure'
import styles from '../styles/results.module.css'
import { endedText, unfinishedText } from './analysisStatus'
import { ReportTable } from './ReportTable'
import type { ViewCharts } from './WorkerChart'
import { trialNotAnalysed } from './trialNotes'

const DONE = 'done'
const TITLE = 'Scorecard'
const ABOUT =
  "The figures that say whether the strategy is worth running, for any strategy: the engine's own, with intervals from a block bootstrap of the session days, beside the return on the margin the positions blocked."
const SCORED = ['net_pnl', 'sharpe', 'calmar', 'max_drawdown', 'psr_0', 'min_trl', 'sessions', 'enough_data'].map(
  (name) => `scorecard.${name}`,
)
const ENOUGH = 'scorecard.enough_data'
const ON_MARGIN = [
  'margin.return_on_peak_margin',
  'margin.return_on_peak_margin_annualised',
  'margin.sharpe_on_peak_margin',
]
const KNOWN_DAYS = 'margin.return_on_peak_margin_known_days'
const NOT_IN_REPORT = 'The analysis of this view is older than the scorecard: ask for the full analysis again to see it.'

export interface ScorecardView {
  charts: ViewCharts
  margin: RunAnalysis | null
}

type Listed = [string, AnalysisItem][]

function listed(report: AnalysisReport | undefined, names: readonly string[]): Listed {
  if (report === undefined) {
    return []
  }
  return names.flatMap((name) => {
    const found = report.items[name]
    return found === undefined ? [] : [[name, found] as [string, AnalysisItem]]
  })
}

function marginItems(report: AnalysisReport | undefined): Listed {
  const whole = listed(report, ON_MARGIN)
  const known = whole.some(([, item]) => item.value !== null) ? [] : listed(report, [KNOWN_DAYS])
  return [...whole, ...known]
}

function ruleOf(report: AnalysisReport) {
  const rule = report.items[ENOUGH]?.params?.rule
  return typeof rule === 'string' ? rule : null
}

function marginNote(margin: RunAnalysis | null, report: AnalysisReport | undefined) {
  if (margin === null) {
    return 'Return on margin: no margin has been worked out for this view; the Margin used section offers it.'
  }
  if (margin.status !== DONE) {
    return 'Return on margin: shown once the margin of this view is worked out.'
  }
  return report === undefined ? 'Reading the return on margin…' : null
}

function Scored({ id, margin }: { id: string; margin: RunAnalysis | null }) {
  const report = useReport(id)
  const onMargin = useReport(margin?.analysis_id ?? '', margin?.status === DONE)
  const found = report.data
  if (found === undefined) {
    return report.error ? <ReadFailure what="The scorecard" query={report} /> : <p className={styles.note}>Reading the scorecard…</p>
  }
  const scored = listed(found, SCORED)
  if (scored.length === 0) {
    return <p className={styles.note}>{NOT_IN_REPORT}</p>
  }
  const rule = ruleOf(found)
  const note = marginNote(margin, onMargin.data)
  return (
    <>
      <ReportTable title={TITLE} items={[...scored, ...marginItems(onMargin.data)]} />
      {rule && <p className={styles.note}>Enough data: {rule}.</p>}
      {note && <p className={styles.note}>{note}</p>}
      <ReadFailure what="The return on margin" query={onMargin} />
    </>
  )
}

function Followed({ charts, suite, margin }: { charts: ViewCharts; suite: RunAnalysis; margin: RunAnalysis | null }) {
  const analysis = useAnalysis(suite.analysis_id)
  const status = analysis.data?.status ?? suite.status
  if (status === DONE) {
    return <Scored id={suite.analysis_id} margin={margin} />
  }
  const waiting = unfinishedText(status, analysis.data?.starts_after_ts ?? charts.starts)
  if (waiting !== null) {
    return <p className={styles.note}>Given by the full analysis of this view: {waiting}</p>
  }
  return <p className={styles.note}>{endedText(status, analysis.data?.summary) ?? 'Given by the full analysis of this view.'}</p>
}

export function ScorecardGroup({ charts, margin }: ScorecardView) {
  return (
    <Card title={TITLE} description={ABOUT}>
      {charts.suite === null ? (
        <p className={styles.note}>
          {charts.trial
            ? trialNotAnalysed('full analysis', false)
            : 'Given by the full analysis of this view, which has not been worked out.'}
        </p>
      ) : (
        <Followed charts={charts} suite={charts.suite} margin={margin} />
      )}
    </Card>
  )
}
