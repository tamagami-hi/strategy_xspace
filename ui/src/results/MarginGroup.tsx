import { useReport } from '../api/queries/analyses'
import type { Metrics, RunAnalysis } from '../api/types'
import type { AnalysisItem, AnalysisReport } from '../api/types/analyses'
import { Card } from '../components/Card'
import { ReadFailure } from '../components/ReadFailure'
import { counted } from '../format/counts'
import { UNKNOWN } from '../format/unknown'
import styles from '../styles/results.module.css'
import { valueText } from './analysisValues'
import { percentText } from './measureText'
import { ReadBody, type ReadView } from './ReadGroup'
import { EXCL_BROKERAGE, NEEDS_CAPITAL_TEXT, TileGrid, type TileView } from './Tiles'

const MARGIN = 'margin'
const LABEL = 'exchange margin, latest published parameters, no broker add-ons'
const PEAK = 'margin.peak_margin'
const SHARE = 'margin.peak_margin_share_of_capital'
const ABOVE = 'margin.days_margin_above_capital'
const ON_PEAK = 'margin.return_on_peak_margin'
const UNKNOWN_DAYS = 'margin.days_unknown'
const HELD = 'margin.days_held'
const KNOWN_PEAK = 'margin.peak_margin_known_days'
const KNOWN_SHARE = 'margin.peak_margin_share_of_capital_known_days'
const KNOWN_ON_PEAK = 'margin.return_on_peak_margin_known_days'
const NOT_IN_REPORT = 'not in this report'
const AGAIN = 'Work out the margin again for it'

export interface MarginView extends ReadView {
  margin: RunAnalysis | null
  metrics: Metrics | undefined
  capitalPaise: number | null
}

function said(item: AnalysisItem | undefined, key: string) {
  const text = item?.params?.[key]
  return typeof text === 'string' ? text : ''
}

function signOf(value: number): TileView['tone'] {
  return value > 0 ? 'gain' : value < 0 ? 'loss' : undefined
}

function toneOf(item: AnalysisItem, signed: boolean): TileView['tone'] {
  if (item.value === null) {
    return item.needs === 'capital' ? undefined : 'unknown'
  }
  return signed ? signOf(item.value) : undefined
}

function itemTile(label: string, name: string, report: AnalysisReport, sample = '', signed = false): TileView {
  const item = report.items[name]
  if (item === undefined) {
    return { label, value: NOT_IN_REPORT, sample: AGAIN }
  }
  return { label, value: valueText(name, item), tone: toneOf(item, signed), sample }
}

function viewDays(metrics: Metrics | undefined) {
  const days = metrics?.net_pnl.n
  return typeof days === 'number' ? ` of the view's ${counted(days, 'days')}` : ''
}

function heldDays(report: AnalysisReport) {
  const held = report.items[HELD]?.value
  return typeof held === 'number' ? counted(held, 'held days') : null
}

function gainOnCapital(metrics: Metrics | undefined, capitalPaise: number | null): TileView {
  const label = 'Gain on capital'
  const net = metrics?.net_pnl.value
  const basis = metrics?.labels.includes(EXCL_BROKERAGE) ? `the net P&L ${EXCL_BROKERAGE}` : 'the net P&L'
  const sample = `${basis}${viewDays(metrics)} over the capital entered`
  if (capitalPaise === null) {
    return { label, value: NEEDS_CAPITAL_TEXT, sample }
  }
  if (typeof net !== 'number') {
    return { label, value: UNKNOWN, tone: 'unknown', sample }
  }
  return { label, value: percentText(net / capitalPaise), tone: signOf(net), sample }
}

function unknownLine(report: AnalysisReport) {
  const item = report.items[UNKNOWN_DAYS]
  if (typeof item?.value !== 'number' || item.value === 0) {
    return null
  }
  const of = item.n === undefined ? '' : ` of ${counted(item.n, 'held days')}`
  const why = said(item, 'reading')
  return `Margin unknown on ${counted(item.value, 'days')}${of}${why && `: ${why}`}. A figure that needs those days stays unknown.`
}

function KnownDays({ report }: { report: AnalysisReport }) {
  if (report.items[KNOWN_PEAK] === undefined) {
    return null
  }
  const over = (name: string) => said(report.items[name], 'reading')
  const views = [
    itemTile('Peak margin, known days', KNOWN_PEAK, report, over(KNOWN_PEAK)),
    itemTile('Share of the capital, known days', KNOWN_SHARE, report, over(KNOWN_SHARE)),
    itemTile("Gain on the known days' peak margin", KNOWN_ON_PEAK, report, over(KNOWN_ON_PEAK), true),
  ]
  return (
    <>
      <p className={styles.note}>Over only the held days whose margin is known:</p>
      <TileGrid label="Margin over the known days" views={views} />
    </>
  )
}

function MarginTiles({ id, metrics, capitalPaise }: { id: string; metrics: Metrics | undefined; capitalPaise: number | null }) {
  const report = useReport(id)
  const found = report.data
  if (found === undefined) {
    return report.error ? <ReadFailure what="The margin" query={report} /> : <p className={styles.note}>Reading the margin…</p>
  }
  const peak = found.items[PEAK]
  const held = heldDays(found)
  const over = held === null ? '' : `over ${held}`
  const views = [
    itemTile('Peak margin used', PEAK, found, [said(peak, 'reading'), over].filter(Boolean).join('; ')),
    itemTile('Share of the capital entered', SHARE, found, ['the peak margin over the capital', over].filter(Boolean).join(', ')),
    itemTile('Days above the capital entered', ABOVE, found, held === null ? '' : `of ${held}`),
    gainOnCapital(metrics, capitalPaise),
    itemTile('Gain on peak margin', ON_PEAK, found, `the net P&L${viewDays(metrics)} over the peak margin`, true),
  ]
  const unknown = unknownLine(found)
  const label = said(peak, 'label')
  return (
    <>
      {label && label !== LABEL && <p className={styles.note}>Its figure: {label}.</p>}
      <TileGrid label="Margin beside the capital" views={views} />
      {unknown && <p className={styles.unverified}>{unknown}</p>}
      <KnownDays report={found} />
    </>
  )
}

export function MarginGroup(view: MarginView) {
  const read = {
    view,
    kind: MARGIN,
    what: MARGIN,
    shown: (id: string) => <MarginTiles id={id} metrics={view.metrics} capitalPaise={view.capitalPaise} />,
  }
  return (
    <Card title="Margin used" description={`The margin the positions blocked beside the capital entered: ${LABEL}.`}>
      <ReadBody read={read} row={view.margin} />
    </Card>
  )
}
