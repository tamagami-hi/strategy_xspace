import { useAnalysis, useFigure, useReport, useRequestAnalysis } from '../api/queries/analyses'
import type { AnalysisDetail, AnalysisItem, AnalysisReport, NewAnalysis } from '../api/types/analyses'
import { percentOfFraction } from '../builder/values'
import { PlotlyFigure } from '../charts/PlotlyFigure'
import { formatRupees } from '../format/rupees'
import { istTime } from '../format/time'
import { UNKNOWN } from '../format/unknown'
import { Problems } from '../pages/admin/Problems'
import { FailedRead } from '../components/FailedRead'
import styles from '../styles/results.module.css'

const PAISE_UNIT = 'paise'
const SIGNIFICANT_DIGITS = 4
const WHOLE_CAPITAL = 1

export function queuedText(startsTs: number | null) {
  return startsTs === null ? 'analysis queued' : `analysis queued, starts after ${istTime(startsTs)}`
}

function significant(value: number) {
  return String(Number(value.toPrecision(SIGNIFICANT_DIGITS)))
}

function scaled(unit = '') {
  if (unit.startsWith(PAISE_UNIT)) {
    return { show: formatRupees, suffix: unit.slice(PAISE_UNIT.length) }
  }
  return { show: significant, suffix: unit === '' ? '' : ` ${unit}` }
}

function unknownText({ error, params }: AnalysisItem) {
  const reason = error ?? params?.reason
  return typeof reason === 'string' ? `${UNKNOWN}: ${reason}` : UNKNOWN
}

function valueOf(item: AnalysisItem) {
  if (item.value === null) {
    return item.needs ? `needs ${item.needs}` : unknownText(item)
  }
  const { show, suffix } = scaled(item.unit)
  return `${show(item.value)}${suffix}`
}

function intervalOf(item: AnalysisItem) {
  if (!item.ci) {
    return ''
  }
  const { show, suffix } = scaled(item.unit)
  const [low, high] = item.ci
  return `${show(low)} to ${show(high)}${suffix}`
}

function ruinText(level: unknown) {
  if (typeof level !== 'number') {
    return ''
  }
  return level === WHOLE_CAPITAL ? 'ruin at equity reaching zero' : `ruin at a loss of ${percentOfFraction(level)}% of capital`
}

function pValueText(value: unknown) {
  return typeof value === 'number' ? `p-value ${significant(value)}` : ''
}

function said(text: unknown) {
  return typeof text === 'string' ? text : ''
}

function methodOf({ method, params }: AnalysisItem) {
  const notes = [ruinText(params?.ruin_level), pValueText(params?.p_value), said(params?.reading), said(params?.label)]
  return [method, ...notes].filter(Boolean).join('; ')
}

function partialText({ failed, missing }: AnalysisReport) {
  const parts = [
    failed.length > 0 ? `${failed.join(', ')} failed` : '',
    missing.figures?.length ? `figures not drawn: ${missing.figures.join(', ')}` : '',
    missing.tables?.length ? `tables not written: ${missing.tables.join(', ')}` : '',
  ]
  return `This report is partial: ${parts.filter((part) => part !== '').join('; ')}`
}

function ReportTable({ report }: { report: AnalysisReport }) {
  return (
    <div className={styles.wide}>
      <table aria-label="The analysis in numbers" className={styles.metrics}>
        <thead>
          <tr>
            {['Number', 'Value', 'Basis', 'Interval', 'Method', 'Seed'].map((header) => (
              <th key={header}>{header}</th>
            ))}
          </tr>
        </thead>
        <tbody>
          {Object.entries(report.items).map(([name, item]) => (
            <tr key={name}>
              <td>{name}</td>
              <td>{valueOf(item)}</td>
              <td>{item.n}</td>
              <td>{intervalOf(item)}</td>
              <td>{methodOf(item)}</td>
              <td>{item.seed}</td>
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  )
}

function AnalysisFigure({ id, name }: { id: string; name: string }) {
  const figure = useFigure(id, name)
  return (
    <>
      <Problems error={figure.error} />
      {figure.data && <PlotlyFigure label={name} figure={figure.data} />}
    </>
  )
}

function Finished({ detail }: { detail: AnalysisDetail }) {
  const report = useReport(detail.id)
  return (
    <>
      <Problems error={report.error} />
      {report.data?.status === 'partial' && <p className={styles.unverified}>{partialText(report.data)}</p>}
      {report.data && <ReportTable report={report.data} />}
      {detail.figures.map((name) => (
        <AnalysisFigure key={name} id={detail.id} name={name} />
      ))}
    </>
  )
}

function requestOf(detail: AnalysisDetail): NewAnalysis {
  const { subject_kind, subject_ids, kind, parameters, adjustment_id: adjustment, seed } = detail
  return {
    subject_kind,
    subject_ids,
    kind,
    parameters,
    ...(adjustment === null ? {} : { adjustment_id: adjustment }),
    ...(seed === null ? {} : { seed }),
  }
}

function Failed({ detail, canAgain }: { detail: AnalysisDetail | undefined; canAgain: boolean }) {
  const again = useRequestAnalysis()
  return (
    <>
      <p role="alert" className={styles.problem}>
        {detail?.summary?.error ?? 'The analysis failed'}
      </p>
      {detail && canAgain && (
        <div>
          <button type="button" disabled={again.isPending} onClick={() => again.mutate(requestOf(detail))}>
            Analyse again
          </button>
        </div>
      )}
      {again.data && <p className={styles.note}>{queuedText(again.data.starts_after_ts)}</p>}
      <Problems error={again.error} />
    </>
  )
}

export function AnalysisView({
  id,
  listed,
  starts,
  canAgain,
}: {
  id: string
  listed: string | null
  starts: number | null
  canAgain: boolean
}) {
  const analysis = useAnalysis(id)
  const detail = analysis.data
  const status = detail?.status ?? listed
  if (status === 'queued') {
    return <p className={styles.note}>{queuedText(detail?.starts_after_ts ?? starts)}</p>
  }
  if (status === 'claimed' || status === 'running') {
    return <p className={styles.note}>analysis running</p>
  }
  if (status === 'failed' || status === 'cancelled') {
    return <Failed detail={detail} canAgain={canAgain} />
  }
  if (detail !== undefined) {
    return <Finished detail={detail} />
  }
  if (analysis.error) {
    return <FailedRead what="The analysis" error={analysis.error} />
  }
  return <p className={styles.note}>Reading the analysis…</p>
}
