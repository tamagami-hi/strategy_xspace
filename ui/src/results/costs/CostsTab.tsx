import type { Metrics } from '../../api/types'
import { Card } from '../../components/Card'
import styles from '../../styles/results.module.css'
import { MarginGroup, type MarginView } from '../MarginGroup'
import { SuiteFigures, SuiteNote, useSuite } from '../Suite'
import { TileGrid } from '../Tiles'
import type { ViewCharts } from '../ChartCard'
import { COSTS } from '../categories'
import { COST_CHARTS } from '../placedCharts'
import { SlippageSection } from '../slippage/SlippageSection'
import { type TileBasis, metricTiles } from '../tileViews'

export function CostsTab({
  run,
  view,
  delay,
  metrics,
  basis,
  charts,
  margin,
}: {
  run: string
  view: string
  delay: number
  metrics: Metrics | undefined
  basis: TileBasis
  charts: ViewCharts
  margin: MarginView
}) {
  const suite = useSuite(charts)
  if (!metrics) {
    return <p className={styles.note}>Reading the metrics…</p>
  }
  return (
    <section aria-label="Costs and margin" className={styles.section}>
      <Card title={COSTS.title} description={COSTS.about}>
        <TileGrid label={COSTS.title} views={metricTiles(COSTS.lines, metrics, basis)} />
        <SuiteNote charts={charts} suite={suite} what="Its charts come" />
        <SuiteFigures suite={suite} names={COST_CHARTS} />
        <SlippageSection run={run} view={view} delay={delay} />
      </Card>
      <MarginGroup {...margin} />
    </section>
  )
}
