import { Link } from '@tanstack/react-router'
import { useAnalysis, useReport, useTable } from '../api/queries/analyses'
import type { DayRow, RunAnalysis } from '../api/types'
import type { AnalysisItem, AnalysisReport } from '../api/types/analyses'
import { Card } from '../components/Card'
import { ReadFailure } from '../components/ReadFailure'
import { counted } from '../format/counts'
import styles from '../styles/results.module.css'
import { figureLine, figureTitle, itemLabel } from './analysisLabels'
import { valueText } from './analysisValues'
import { unknownDaysText } from './attributionUnknown'
import { ReadBody, type ReadView } from './ReadGroup'
import { SplitNotes, type SplitRead, TimeNote, timeOfRows } from './SplitNotes'
import { TileGrid, type TileView } from './Tiles'
import { ChartCard } from './ChartCard'
import { FigureBody } from './AnalysisView'
import { KEPT_PARTS, KEPT_SHARES, keptItems, keptRows } from './keptAttribution'

const ATTRIBUTION = 'attribution'
const SPLIT = 'profit split'
const HOLDING = 'holding.over_holding_on'
const PARTS = ['theta', 'delta', 'gamma', 'vega', 'execution', 'residual', 'unread']
const SHARES = ['residual_share', 'coverage']
const FIGURES = [
  'attribution_stack',
  'attribution_held_theta',
  'attribution_held_delta',
  'attribution_held_gamma',
  'attribution_held_vega',
  'attribution_book',
]
const RUPEES = '₹'
const NOT_IN_REPORT = 'not in this report'
const DAYS_TABLE = 'attribution_days'
const MINUTES = 'minutes'
const ABOUT =
  'The profit before charges, split into time decay, direction, movement, volatility, the prices filled at and what none ' +
  'of them explains. The market is read again at each fill and every 5 minutes while a trade was open: from the ' +
  'per-second archive, or from the 1-minute files for a run on candles. An adjustment keeps it to its own days. ' +
  'The same read says what each stop or target that opened new legs made against holding on.'

export interface AttributionView extends ReadView {
  underlying: string | undefined
  attribution: RunAnalysis | null
  days: DayRow[] | undefined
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

function tileOf(name: string, report: Pick<AnalysisReport, 'items'>): TileView {
  const key = `${ATTRIBUTION}.${name}`
  const label = itemLabel(key)
  const item = report.items[key]
  if (item === undefined) {
    return { label, value: NOT_IN_REPORT, sample: '' }
  }
  const sample = item.unit === RUPEES && item.n !== undefined ? `over ${counted(item.n, 'days')}` : ''
  return { label, value: valueText(key, item), tone: toneOf(item), sample }
}

function heldOnTile(report: Pick<AnalysisReport, 'items'>): TileView | null {
  const item = report.items[HOLDING]
  if (item === undefined || item.n === 0) {
    return null
  }
  const tone = item.value === null ? 'unknown' : item.value > 0 ? 'gain' : item.value < 0 ? 'loss' : undefined
  const sample = item.n === undefined ? '' : `over ${counted(item.n, 'adjustments')}`
  return { label: itemLabel(HOLDING), value: valueText(HOLDING, item), tone, sample }
}

function AttributionTiles({ id, read }: { id: string; read: SplitRead }) {
  const report = useReport(id)
  const analysis = useAnalysis(id)
  const found = report.data
  if (found === undefined) {
    return report.error ? <ReadFailure what="The profit split" query={report} /> : <p className={styles.note}>Reading the profit split…</p>
  }
  const figures = FIGURES.filter((name) => analysis.data?.figures.includes(name))
  const held = heldOnTile(found)
  const why = unknownDaysText(found.items[`${ATTRIBUTION}.delta`])
  return (
    <>
      <TileGrid label="Where the profit came from" views={PARTS.map((name) => tileOf(name, found))} />
      <TileGrid label="How much was read" views={SHARES.map((name) => tileOf(name, found))} />
      {why && <p className={styles.unverified}>{why}</p>}
      <SplitNotes id={id} read={read} />
      {held && <TileGrid label="Adjustments against holding on" views={[held]} />}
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
        <OpenLink id={id} /> for its tables, day by day and moment by moment.
      </p>
    </>
  )
}

function OpenLink({ id }: { id: string }) {
  return (
    <Link to="/analyses/$id" params={{ id }}>
      Open the profit split
    </Link>
  )
}

function KeptTiles({ id, days, read }: { id: string; days: DayRow[] | undefined; read: SplitRead }) {
  const table = useTable(id, DAYS_TABLE)
  if (table.data === undefined || days === undefined) {
    return table.error ? <ReadFailure what="The profit split" query={table} /> : <p className={styles.note}>Reading the profit split…</p>
  }
  const report = { items: keptItems(table.data.rows, days) }
  const rows = keptRows(table.data.rows, days)
  const kept = counted(rows.length, 'days')
  const time = timeOfRows(table.data.rows, rows)
  const why = unknownDaysText(report.items[`${ATTRIBUTION}.delta`])
  return (
    <>
      <TileGrid label="Where the profit came from" views={KEPT_PARTS.map((name) => tileOf(name, report))} />
      <TileGrid label="How much was read" views={KEPT_SHARES.map((name) => tileOf(name, report))} />
      {why && <p className={styles.unverified}>{why}</p>}
      {rows.some((row) => row.source === MINUTES) ? <SplitNotes id={id} read={read} time={time} /> : <TimeNote read={read} time={time} />}
      <p className={styles.note}>
        The run's profit split, worked out once on its base view and kept to this view's {kept} with a trade open; its
        slippage percentage and charges are not in it. <OpenLink id={id} /> for the base view's tables and charts.
      </p>
    </>
  )
}

export function AttributionGroup(view: AttributionView) {
  const kept = view.adjustment !== null
  const read: SplitRead = {
    underlying: view.underlying,
    view: { ...view, adjustment: null },
    kind: ATTRIBUTION,
    what: SPLIT,
    shown: (id) => (kept ? <KeptTiles id={id} days={view.days} read={read} /> : <AttributionTiles id={id} read={read} />),
  }
  return (
    <Card title="Where the profit came from" description={ABOUT}>
      <ReadBody read={read} row={view.attribution} />
    </Card>
  )
}
