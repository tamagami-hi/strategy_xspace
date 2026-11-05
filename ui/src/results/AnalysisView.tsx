import { useAnalysis, useFigure, useReport, useRequestAnalysis } from '../api/queries/analyses'
import type { AnalysisDetail, AnalysisItem, AnalysisReport, NewAnalysis } from '../api/types/analyses'
import { percentOfFraction } from '../builder/values'
import { PlotlyFigure } from '../charts/PlotlyFigure'
import { formatRupees } from '../format/rupees'
import { UNKNOWN } from '../format/unknown'
import { Problems } from '../pages/admin/Problems'
import { FailedRead } from '../components/FailedRead'
import styles from '../styles/results.module.css'
import { endedText, requestedText, unfinishedText } from './analysisStatus'

const PAISE_UNIT = 'paise'
const RUPEE_UNIT = '₹'
const PAISE_PER_RUPEE = 100
const SIGNIFICANT_DIGITS = 4
const WHOLE_CAPITAL = 1

function significant(value: number) {
  return String(Number(value.toPrecision(SIGNIFICANT_DIGITS)))
}

function rupeesText(rupees: number) {
  return formatRupees(rupees * PAISE_PER_RUPEE)
}

function scaled(unit = '') {
  if (unit.startsWith(PAISE_UNIT)) {
    return { show: formatRupees, suffix: unit.slice(PAISE_UNIT.length) }
  }
  if (unit.startsWith(RUPEE_UNIT)) {
    return { show: rupeesText, suffix: unit.slice(RUPEE_UNIT.length) }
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

function Failed({
  text,
  detail,
  canAgain,
  onAgain,
}: {
  text: string
  detail: AnalysisDetail | undefined
  canAgain: boolean
  onAgain?: () => void
}) {
  const again = useRequestAnalysis()
  return (
    <>
      <p role="alert" className={styles.problem}>
        {text}
      </p>
      {detail && canAgain && (
        <div>
          <button type="button" disabled={again.isPending} onClick={() => (onAgain ? onAgain() : again.mutate(requestOf(detail)))}>
            Analyse again
          </button>
        </div>
      )}
      {again.data && <p className={styles.note}>{requestedText(again.data.starts_after_ts)}</p>}
      <Problems error={again.error} />
    </>
  )
}

export function AnalysisView({
  id,
  listed,
  starts,
  canAgain,
  onAgain,
}: {
  id: string
  listed: string | null
  starts: number | null
  canAgain: boolean
  onAgain?: () => void
}) {
  const analysis = useAnalysis(id)
  const detail = analysis.data
  const status = detail?.status ?? (analysis.error ? null : listed)
  const unfinished = unfinishedText(status, detail?.starts_after_ts ?? starts)
  if (unfinished !== null) {
    return <p className={styles.note}>{unfinished}</p>
  }
  const ended = endedText(status, detail?.summary)
  if (ended !== null) {
    return <Failed text={ended} detail={detail} canAgain={canAgain} onAgain={onAgain} />
  }
  if (detail !== undefined) {
    return <Finished detail={detail} />
  }
  if (analysis.error) {
    return <FailedRead what="The analysis" error={analysis.error} />
  }
  return <p className={styles.note}>Reading the analysis…</p>
}
