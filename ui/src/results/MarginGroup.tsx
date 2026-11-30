import { useAnalysis, useReport, useRequestAnalysis } from '../api/queries/analyses'
import type { Metrics, RunAnalysis } from '../api/types'
import type { AnalysisItem, AnalysisReport } from '../api/types/analyses'
import { Card } from '../components/Card'
import { ReadFailure } from '../components/ReadFailure'
import { counted } from '../format/counts'
import { UNKNOWN } from '../format/unknown'
import { Problems } from '../pages/admin/Problems'
import styles from '../styles/results.module.css'
import { endedText, requestedText, unfinishedText } from './analysisStatus'
import { valueText } from './analysisValues'
import { percentText } from './measureText'
import { EXCL_BROKERAGE, NEEDS_CAPITAL_TEXT, TileGrid, type TileView } from './Tiles'

const MARGIN = 'margin'
const DONE = 'done'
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

export interface MarginView {
  run: string
  adjustment: string | null
  margin: RunAnalysis | null
  metrics: Metrics | undefined
  capitalPaise: number | null
  canRequest: boolean
  starts: number | null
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

function WorkItOut({ view, text }: { view: MarginView; text: string }) {
  const request = useRequestAnalysis()
  const ask = () =>
    request.mutate({
      subject_kind: 'run',
      subject_ids: [view.run],
      kind: MARGIN,
      parameters: {},
      ...(view.adjustment === null ? {} : { adjustment_id: view.adjustment }),
    })
  if (request.data) {
    return <p className={styles.note}>{requestedText(request.data.starts_after_ts)}</p>
  }
  return (
    <>
      <p className={styles.note}>{text}</p>
      {view.canRequest && (
        <div>
          <button type="button" disabled={request.isPending} onClick={ask}>
            Work out the margin
          </button>
        </div>
      )}
      <Problems error={request.error} />
    </>
  )
}

function Followed({ view, margin }: { view: MarginView; margin: RunAnalysis }) {
  const analysis = useAnalysis(margin.analysis_id)
  const detail = analysis.data
  const status = detail?.status ?? (analysis.error ? null : margin.status)
  const unfinished = unfinishedText(status, detail?.starts_after_ts ?? view.starts)
  if (unfinished !== null) {
    return <p className={styles.note}>Working out the margin: {unfinished}</p>
  }
  const ended = endedText(status, detail?.summary)
  if (ended !== null) {
    return <WorkItOut view={view} text={ended} />
  }
  if (analysis.error) {
    return <ReadFailure what="The margin" query={analysis} />
  }
  if (detail === undefined) {
    return <p className={styles.note}>Reading the margin…</p>
  }
  return <MarginTiles id={margin.analysis_id} metrics={view.metrics} capitalPaise={view.capitalPaise} />
}

function Worked({ view, margin }: { view: MarginView; margin: RunAnalysis }) {
  if (margin.status === DONE) {
    return <MarginTiles id={margin.analysis_id} metrics={view.metrics} capitalPaise={view.capitalPaise} />
  }
  return <Followed view={view} margin={margin} />
}

export function MarginGroup(view: MarginView) {
  return (
    <Card title="Margin used" description={`The margin the positions blocked beside the capital entered: ${LABEL}.`}>
      {view.margin === null ? (
        <WorkItOut view={view} text="No margin has been worked out for this view." />
      ) : (
        <Worked view={view} margin={view.margin} />
      )}
    </Card>
  )
}
