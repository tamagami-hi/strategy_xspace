import { Link } from '@tanstack/react-router'
import { useAnalysis, useReport } from '../api/queries/analyses'
import type { RunAnalysis } from '../api/types'
import type { AnalysisItem, AnalysisReport } from '../api/types/analyses'
import { Card } from '../components/Card'
import { ReadFailure } from '../components/ReadFailure'
import { counted } from '../format/counts'
import styles from '../styles/results.module.css'
import { figureLine, figureTitle, itemLabel } from './analysisLabels'
import { valueText } from './analysisValues'
import { ReadBody, type ReadView } from './ReadGroup'
import { TileGrid, type TileView } from './Tiles'
import { ChartCard } from './WorkerChart'
import { FigureBody } from './AnalysisView'

const ATTRIBUTION = 'attribution'
const PARTS = ['delta', 'gamma', 'theta', 'vega', 'execution', 'residual', 'unread']
const SHARES = ['residual_share', 'coverage']
const FIGURES = ['attribution_stack', 'attribution_book']
const RUPEES = '₹'
const NOT_IN_REPORT = 'not in this report'
const ABOUT =
  "The view's gross P&L split into delta, gamma, theta, vega, execution and a residual, from the market read again " +
  'at each fill and every 300 seconds while a position was held. Every run on per-second data works it out after it ends.'

export interface AttributionView extends ReadView {
  attribution: RunAnalysis | null
}

function toneOf(item: AnalysisItem): TileView['tone'] {
  if (item.value === null) {
    return 'unknown'
  }
  if (item.unit !== RUPEES) {
    return undefined
  }
  return item.value > 0 ? 'gain' : item.value < 0 ? 'loss' : undefined
}

function tileOf(name: string, report: AnalysisReport): TileView {
  const key = `${ATTRIBUTION}.${name}`
  const label = itemLabel(key)
  const item = report.items[key]
  if (item === undefined) {
    return { label, value: NOT_IN_REPORT, sample: '' }
  }
  const sample = item.unit === RUPEES && item.n !== undefined ? `over ${counted(item.n, 'days')}` : ''
  return { label, value: valueText(key, item), tone: toneOf(item), sample }
}

function AttributionTiles({ id }: { id: string }) {
  const report = useReport(id)
  const analysis = useAnalysis(id)
  const found = report.data
  if (found === undefined) {
    return report.error ? <ReadFailure what="The attribution" query={report} /> : <p className={styles.note}>Reading the attribution…</p>
  }
  const figures = FIGURES.filter((name) => analysis.data?.figures.includes(name))
  return (
    <>
      <TileGrid label="The gross by Greek" views={PARTS.map((name) => tileOf(name, found))} />
      <TileGrid label="How much was read" views={SHARES.map((name) => tileOf(name, found))} />
      {figures.length > 0 && (
        <div className={styles.figures}>
          {figures.map((name) => (
            <ChartCard key={name} title={figureTitle(name)} line={figureLine(name)}>
              <FigureBody id={id} name={name} />
            </ChartCard>
          ))}
        </div>
      )}
      <p className={styles.note}>
        <Link to="/analyses/$id" params={{ id }}>
          Open the attribution
        </Link>{' '}
        for its tables, day by day and read by read.
      </p>
    </>
  )
}

export function AttributionGroup(view: AttributionView) {
  const read = { view, kind: ATTRIBUTION, what: ATTRIBUTION, shown: (id: string) => <AttributionTiles id={id} /> }
  return (
    <Card title="Greek attribution" description={ABOUT}>
      <ReadBody read={read} row={view.attribution} />
    </Card>
  )
}
