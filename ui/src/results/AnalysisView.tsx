import { useAnalysis, useFigure, useReport, useRequestAnalysis } from '../api/queries/analyses'
import type { AnalysisDetail, AnalysisItem, AnalysisReport, NewAnalysis } from '../api/types/analyses'
import { Card } from '../components/Card'
import { percentOfFraction } from '../builder/values'
import { PlotlyFigure } from '../charts/PlotlyFigure'
import { formatRupees } from '../format/rupees'
import { UNKNOWN } from '../format/unknown'
import { Problems, problemsOf } from '../pages/admin/Problems'
import { FailedRead } from '../components/FailedRead'
import { ReadAgain } from '../components/ReadAgain'
import { ReadFailure, failedFirst } from '../components/ReadFailure'
import styles from '../styles/results.module.css'
import {
  GROUP_ORDER,
  OTHER_GROUP,
  figureLine,
  figureTitle,
  groupAbout,
  groupOfFigure,
  groupOfItem,
  itemLabel,
} from './analysisLabels'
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
  return level === WHOLE_CAPITAL
    ? 'ruin at equity reaching zero'
    : `ruin at a loss of ${percentOfFraction(level)}% of capital`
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

function ReportTable({ title, items }: { title: string; items: [string, AnalysisItem][] }) {
  return (
    <div className={styles.wide}>
      <table aria-label={`${title} in numbers`} className={styles.metrics}>
        <thead>
          <tr>
            {['Number', 'Value', 'Basis', 'Interval', 'Method', 'Seed'].map((header) => (
              <th key={header}>{header}</th>
            ))}
          </tr>
        </thead>
        <tbody>
          {items.map(([name, item]) => (
            <tr key={name}>
              <td title={name}>{itemLabel(name)}</td>
              <td data-figure={item.value !== null || undefined}>{valueOf(item)}</td>
              <td data-figure>{item.n}</td>
              <td data-figure>{intervalOf(item)}</td>
              <td>{methodOf(item)}</td>
              <td data-figure>{item.seed}</td>
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  )
}

export function FigureBody({ id, name }: { id: string; name: string }) {
  const figure = useFigure(id, name)
  return (
    <>
      <ReadFailure what="The figure" query={figure} alone={problemsOf} />
      {!failedFirst(figure) && <PlotlyFigure label={figureTitle(name)} figure={figure.data} />}
    </>
  )
}

function AnalysisFigure({ id, name }: { id: string; name: string }) {
  const line = figureLine(name)
  return (
    <figure className={styles.analysisFigure}>
      <figcaption>
        <h3>{figureTitle(name)}</h3>
        {line && <p>{line}</p>}
      </figcaption>
      <FigureBody id={id} name={name} />
    </figure>
  )
}

function Group({
  id,
  title,
  items,
  figures,
}: {
  id: string
  title: string
  items: [string, AnalysisItem][]
  figures: string[]
}) {
  const body = (
    <>
      {items.length > 0 && <ReportTable title={title} items={items} />}
      {figures.length > 0 && (
        <div className={styles.figures}>
          {figures.map((name) => (
            <AnalysisFigure key={name} id={id} name={name} />
          ))}
        </div>
      )}
    </>
  )
  if (title === OTHER_GROUP) {
    return <div className={styles.section}>{body}</div>
  }
  return (
    <Card title={title} description={groupAbout(title)}>
      {body}
    </Card>
  )
}

function Finished({ detail, leaveOut }: { detail: AnalysisDetail; leaveOut: readonly string[] }) {
  const report = useReport(detail.id)
  const items = Object.entries(report.data?.items ?? {})
  const groups = GROUP_ORDER.map((title) => ({
    title,
    items: items.filter(([name]) => groupOfItem(name) === title),
    figures: detail.figures.filter((name) => groupOfFigure(name) === title),
  })).filter((group) => !leaveOut.includes(group.title) && (group.items.length > 0 || group.figures.length > 0))
  return (
    <>
      <ReadFailure what="The report" query={report} alone={problemsOf} />
      {report.data?.status === 'partial' && <p className={styles.unverified}>{partialText(report.data)}</p>}
      {(report.data || report.error) && groups.map((group) => <Group key={group.title} id={detail.id} {...group} />)}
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
          <button
            type="button"
            disabled={again.isPending}
            onClick={() => (onAgain ? onAgain() : again.mutate(requestOf(detail)))}
          >
            Analyse again
          </button>
        </div>
      )}
      {again.data && <p className={styles.note}>{requestedText(again.data.starts_after_ts)}</p>}
      <Problems error={again.error} />
    </>
  )
}

interface ViewProps {
  id: string
  listed: string | null
  starts: number | null
  canAgain: boolean
  onAgain?: () => void
  leaveOut?: readonly string[]
}

function AnalysisState({
  analysis,
  listed,
  starts,
  canAgain,
  onAgain,
  leaveOut = [],
}: Omit<ViewProps, 'id'> & { analysis: ReturnType<typeof useAnalysis> }) {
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
    return <Finished detail={detail} leaveOut={leaveOut} />
  }
  if (analysis.error) {
    return <FailedRead what="The analysis" error={analysis.error} />
  }
  return <p className={styles.note}>Reading the analysis…</p>
}

export function AnalysisView({ id, ...props }: ViewProps) {
  const analysis = useAnalysis(id)
  return (
    <>
      <ReadAgain what="The analysis" query={analysis} />
      <AnalysisState analysis={analysis} {...props} />
    </>
  )
}
