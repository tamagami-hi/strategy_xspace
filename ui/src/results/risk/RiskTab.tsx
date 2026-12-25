import { useReport } from '../../api/queries/analyses'
import type { DayRow, Metrics } from '../../api/types'
import type { AnalysisReport } from '../../api/types/analyses'
import { Card } from '../../components/Card'
import { ReadFailure } from '../../components/ReadFailure'
import { countText } from '../../format/counts'
import styles from '../../styles/results.module.css'
import tabs from '../../styles/runTabs.module.css'
import { type Suite, SuiteFigures, SuiteNote, inSuite, useSuite } from '../Suite'
import { PlainTable } from '../PlainTable'
import { metricOf } from '../Tiles'
import { FADING_CHARTS } from '../placedCharts'
import type { ViewCharts } from '../ChartCard'
import { daysNote } from '../summary/verdict'
import { chanceOf, numberIn } from '../summary/words'
import type { TileBasis } from '../tileViews'
import { BadDays } from './BadDays'
import { Falls } from './Falls'
import { Simulated } from './Simulated'
import { likelyRows, lossFollowsLoss } from './likely'

const LIKELY = 'Likely ranges'

function chanceText(metrics: Metrics) {
  const chance: unknown = metricOf(metrics, 'psr_0')?.value
  return numberIn(chance) ? `The chance that its true Sharpe ratio is above zero is ${chanceOf(chance)}.` : null
}

function LikelyTable({ report, metrics }: { report: AnalysisReport; metrics: Metrics }) {
  const rows = likelyRows(report.items, metrics)
  if (rows.length === 0) {
    return null
  }
  return (
    <PlainTable label={LIKELY}>
      <thead>
        <tr>
          <th>Figure</th>
          <th>This run</th>
          <th>Likely range</th>
          <th data-number>How sure</th>
          <th data-number>Days counted</th>
        </tr>
      </thead>
      <tbody>
        {rows.map((row) => (
          <tr key={row.name}>
            <th scope="row">{row.name}</th>
            <td data-amount>{row.value}</td>
            <td>{row.range}</td>
            <td data-number>{row.sure}</td>
            <td data-number>{row.days === null ? null : countText(row.days)}</td>
          </tr>
        ))}
      </tbody>
    </PlainTable>
  )
}

function Sure({
  metrics,
  report,
  charts,
  suite,
}: {
  metrics: Metrics
  report: AnalysisReport | undefined
  charts: ViewCharts
  suite: Suite
}) {
  const said = [daysNote(metrics), chanceText(metrics)].filter((line) => line !== null)
  return (
    <Card
      title="How sure are the figures"
      description="The days drawn again many times, in blocks, show how far each figure could move by luck alone."
    >
      {said.map((line) => (
        <p key={line} className={tabs.said}>
          {line}
        </p>
      ))}
      {report && <LikelyTable report={report} metrics={metrics} />}
      <SuiteNote charts={charts} suite={suite} what="The likely ranges come" />
    </Card>
  )
}

function Fading({ report, suite }: { report: AnalysisReport | undefined; suite: Suite }) {
  const follows = report ? lossFollowsLoss(report.items) : null
  const drawn = FADING_CHARTS.some((name) => inSuite(name, suite.figures) !== null)
  if (follows === null && !drawn) {
    return null
  }
  return (
    <Card title="Is it getting weaker" description="The average trade over each 20 days beside the average of every trade so far.">
      <SuiteFigures suite={suite} names={FADING_CHARTS} />
      {follows && <p className={tabs.said}>{follows}</p>}
    </Card>
  )
}

export function RiskTab({
  metrics,
  days,
  basis,
  charts,
}: {
  metrics: Metrics | undefined
  days: DayRow[] | undefined
  basis: TileBasis
  charts: ViewCharts
}) {
  const suite = useSuite(charts)
  const report = useReport(suite.id, suite.done)
  if (!metrics) {
    return <p className={styles.note}>Reading the metrics…</p>
  }
  return (
    <section aria-label="Risk and confidence" className={styles.section}>
      <Falls metrics={metrics} days={days} basis={basis} />
      <BadDays metrics={metrics} days={days} basis={basis} />
      <Sure metrics={metrics} report={report.data} charts={charts} suite={suite} />
      <ReadFailure what="The likely ranges" query={report} />
      {report.data && <Simulated report={report.data} suite={suite} />}
      <Fading report={report.data} suite={suite} />
    </section>
  )
}
