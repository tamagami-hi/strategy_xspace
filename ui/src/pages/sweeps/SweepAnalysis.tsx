import { useReport } from '../../api/queries/analyses'
import { useAnalysis, useFigure } from '../../api/queries/sweeps'
import { PlotlyFigure } from '../../charts/PlotlyFigure'
import { istTime } from '../../format/time'
import styles from '../../styles/runs.module.css'
import { purgeReading } from './purgeText'

const QUEUED = 'analysis queued'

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
  return report.data ? <p className={styles.note}>{purgeReading(report.data)}</p> : null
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
  if (status === 'failed') {
    return (
      <p role="alert" className={styles.problem}>
        {summary?.error ?? 'The analysis failed'}
      </p>
    )
  }
  if (status !== 'done') {
    return <p className={styles.note}>{starts === null ? QUEUED : `${QUEUED}, starts after ${istTime(starts)}`}</p>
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

export function SweepAnalysis({ id, walkForward }: { id: string | null; walkForward: boolean }) {
  return (
    <section className={styles.group} aria-label="The analysis">
      <h3>The analysis</h3>
      {id === null ? <p className={styles.note}>{QUEUED}</p> : <Report id={id} walkForward={walkForward} />}
    </section>
  )
}
