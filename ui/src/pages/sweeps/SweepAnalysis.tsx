import { useAnalysis, useReport } from '../../api/queries/analyses'
import { ACTIVE } from '../../api/queries/runs'
import { useFigure } from '../../api/queries/sweeps'
import { PlotlyFigure } from '../../charts/PlotlyFigure'
import { endedText, noAnalysisText, unfinishedText } from '../../results/analysisStatus'
import styles from '../../styles/runs.module.css'
import { droppedReading, purgeReading } from './purgeText'

function AnalysisFigure({ id, name }: { id: string; name: string }) {
  const figure = useFigure(id, name)
  if (figure.isError) {
    return (
      <p role="alert" className={styles.problem}>
        {figure.error.message}
      </p>
    )
  }
  return figure.data ? <PlotlyFigure label={name} figure={figure.data} /> : null
}

function PurgeReading({ id }: { id: string }) {
  const report = useReport(id)
  if (report.isError) {
    return (
      <p role="alert" className={styles.problem}>
        {report.error.message}
      </p>
    )
  }
  if (!report.data) {
    return null
  }
  return (
    <>
      <p className={styles.note}>{purgeReading(report.data)}</p>
      <p className={styles.note}>{droppedReading(report.data)}</p>
    </>
  )
}

function Report({ id, walkForward }: { id: string; walkForward: boolean }) {
  const analysis = useAnalysis(id)
  if (analysis.isError) {
    return (
      <p role="alert" className={styles.problem}>
        {analysis.error.message}
      </p>
    )
  }
  if (!analysis.data) {
    return <p className={styles.note}>Reading the analysis…</p>
  }
  const { status, starts_after_ts: starts, summary, figures } = analysis.data
  const ended = endedText(status, summary)
  if (ended !== null) {
    return (
      <p role="alert" className={styles.problem}>
        {ended}
      </p>
    )
  }
  const unfinished = unfinishedText(status, starts)
  if (unfinished !== null) {
    return <p className={styles.note}>{unfinished}</p>
  }
  const failed = summary?.failed ?? []
  return (
    <>
      {failed.length > 0 && <p className={styles.problem}>A partial report: {failed.join(', ')} failed</p>}
      {walkForward && <PurgeReading id={id} />}
      {figures.map((name) => (
        <AnalysisFigure key={name} id={id} name={name} />
      ))}
    </>
  )
}

function absentText(sweepStatus: string) {
  if (ACTIVE.includes(sweepStatus)) {
    return 'The analysis comes when the sweep is done.'
  }
  return sweepStatus === 'done' ? noAnalysisText('sweep') : 'This sweep did not finish, so it has no analysis.'
}

export function SweepAnalysis({ id, sweepStatus, walkForward }: { id: string | null; sweepStatus: string; walkForward: boolean }) {
  return (
    <section className={styles.group} aria-label="The analysis">
      <h3>The analysis</h3>
      {id === null ? <p className={styles.note}>{absentText(sweepStatus)}</p> : <Report id={id} walkForward={walkForward} />}
    </section>
  )
}
