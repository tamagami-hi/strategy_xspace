import { causesOf } from '../../format/causes'
import styles from '../../styles/results.module.css'
import type { ViewCharts } from '../ChartCard'
import { SuiteFigures, SuiteNote, inSuite, useSuite } from '../Suite'
import { PATH_CHARTS } from '../placedCharts'

const NONE = 'No trade of this view could be followed while it was open.'
const FOLLOWED_BY = 'exits'

export function PathsPart({ charts }: { charts: ViewCharts }) {
  const suite = useSuite(charts)
  const drawn = PATH_CHARTS.some((name) => inSuite(name, suite.figures) !== null)
  const followed = suite.read && !suite.failed.includes(FOLLOWED_BY)
  const silent = followed && !drawn && causesOf(charts.unknown, 'net_pnl') === null
  return (
    <section aria-label="Paths and exits" className={styles.section}>
      <SuiteNote charts={charts} suite={suite} what="How trades moved while they were open comes" />
      {suite.reading && <p className={styles.note}>Reading the full analysis of this view…</p>}
      <SuiteFigures suite={suite} names={PATH_CHARTS} />
      {silent && <p className={styles.note}>{NONE}</p>}
    </section>
  )
}
