import { isGone } from '../api/gone'
import { useAnalysis, useFigure, useReport, useRequestAnalysis } from '../api/queries/analyses'
import type { AnalysisDetail, AnalysisItem, AnalysisReport, NewAnalysis } from '../api/types/analyses'
import { Card } from '../components/Card'
import { PlotlyFigure } from '../charts/PlotlyFigure'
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
  isWorkersOwn,
  itemPlace,
} from './analysisLabels'
import { REPLACED, endedText, isReplaced, requestedText, unfinishedText } from './analysisStatus'
import { ReportTable } from './ReportTable'

const ALL_ABOVE = 'Every figure of this analysis is in the list above, and each of its charts is on the tab that asks about it.'

function partialText({ failed, missing }: AnalysisReport) {
  const parts = [
    failed.length > 0 ? `${failed.join(', ')} failed` : '',
    missing.figures?.length ? `figures not drawn: ${missing.figures.join(', ')}` : '',
    missing.tables?.length ? `tables not written: ${missing.tables.join(', ')}` : '',
  ]
  return `This report is partial: ${parts.filter((part) => part !== '').join('; ')}`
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

function Finished({ detail, leaveOut, itemsAbove }: { detail: AnalysisDetail; leaveOut: readonly string[]; itemsAbove: boolean }) {
  const report = useReport(detail.id)
  if (isReplaced(detail) || isGone(report.error)) {
    return <p className={styles.note}>{REPLACED}</p>
  }
  const items = Object.entries(report.data?.items ?? {})
    .filter(([name]) => !itemsAbove && isWorkersOwn(name))
    .toSorted(([left], [right]) => itemPlace(left) - itemPlace(right))
  const groups = GROUP_ORDER.map((title) => ({
    title,
    items: items.filter(([name]) => groupOfItem(name) === title),
    figures: detail.figures.filter((name) => groupOfFigure(name) === title && !leaveOut.includes(name)),
  })).filter((group) => !leaveOut.includes(group.title) && (group.items.length > 0 || group.figures.length > 0))
  return (
    <>
      <ReadFailure what="The report" query={report} alone={problemsOf} />
      {report.data?.status === 'partial' && <p className={styles.unverified}>{partialText(report.data)}</p>}
      {report.data && itemsAbove && groups.length === 0 && <p className={styles.note}>{ALL_ABOVE}</p>}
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
  itemsAbove?: boolean
}

function AnalysisState({
  analysis,
  listed,
  starts,
  canAgain,
  onAgain,
  leaveOut = [],
  itemsAbove = false,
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
    return <Finished detail={detail} leaveOut={leaveOut} itemsAbove={itemsAbove} />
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
