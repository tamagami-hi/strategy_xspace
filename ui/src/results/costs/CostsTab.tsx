import type { Metrics } from '../../api/types'
import { Card } from '../../components/Card'
import { partName } from '../../format/causes'
import { formatRupees } from '../../format/rupees'
import { known } from '../../format/unknown'
import { useKept } from '../../pages/shell/kept'
import styles from '../../styles/results.module.css'
import tabs from '../../styles/runTabs.module.css'
import plain from '../../styles/summary.module.css'
import { MarginGroup, type MarginView } from '../MarginGroup'
import { SuiteFigures, SuiteNote, useSuite } from '../Suite'
import { TileGrid } from '../Tiles'
import type { ViewCharts } from '../ChartCard'
import { COSTS } from '../categories'
import { COST_CHARTS, SLIPPAGE_CHARTS } from '../placedCharts'
import { SlippageSection } from '../slippage/SlippageSection'
import { sentence } from '../summary/words'
import { type TileBasis, metricTiles } from '../tileViews'
import { chargeParts, slippageFacts } from './slippage'

const PARTS = 'Charges by part'
const DETAIL = 'slippage by leg, by time of day and fill by fill'

function ChargesTable({ metrics }: { metrics: Metrics }) {
  const parts = chargeParts(metrics)
  if (parts.length === 0) {
    return null
  }
  return (
    <table className={plain.plain} aria-label={PARTS}>
      <thead>
        <tr>
          <th>Charge</th>
          <th data-number>Paid</th>
          <th data-number>Share of the charges</th>
        </tr>
      </thead>
      <tbody>
        {parts.map(({ part, paise, share }) => (
          <tr key={part}>
            <th scope="row">{sentence(partName(part))}</th>
            <td data-number>{known(paise, formatRupees)}</td>
            <td data-number>{share}</td>
          </tr>
        ))}
      </tbody>
    </table>
  )
}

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
  const [deeper, setDeeper] = useKept(`run:${run}:costs:deeper`, false)
  if (!metrics) {
    return <p className={styles.note}>Reading the metrics…</p>
  }
  return (
    <section aria-label="Costs and margin" className={styles.section}>
      <Card title={COSTS.title} description={COSTS.about}>
        <TileGrid label={COSTS.title} views={metricTiles(COSTS.lines, metrics, basis)} />
        <ChargesTable metrics={metrics} />
        <SuiteNote charts={charts} suite={suite} what="Its charts come" />
        <SuiteFigures suite={suite} names={COST_CHARTS} />
      </Card>
      <Card title="Slippage" description="The difference between the price seen when a trade was decided and the price it was filled at.">
        <TileGrid label="Slippage in short" views={slippageFacts(metrics, basis)} />
        <SuiteFigures suite={suite} names={SLIPPAGE_CHARTS} quiet />
        <button type="button" className={tabs.deeper} aria-expanded={deeper} onClick={() => setDeeper(!deeper)}>
          {deeper ? `Hide ${DETAIL}` : `Show ${DETAIL}`}
        </button>
        {deeper && <SlippageSection run={run} view={view} delay={delay} />}
      </Card>
      <MarginGroup {...margin} />
    </section>
  )
}
