import { Link } from '@tanstack/react-router'
import { useState } from 'react'
import { useAnalysis, useReport } from '../../api/queries/analyses'
import { ACTIVE } from '../../api/queries/runs'
import { useStrategyAccess } from '../../api/queries/strategies'
import { useFigure } from '../../api/queries/sweeps'
import type { Sweep } from '../../api/types/sweeps'
import { PlotlyFigure } from '../../charts/PlotlyFigure'
import { Card } from '../../components/Card'
import { Dialog } from '../../components/Dialog'
import { ReadAgain } from '../../components/ReadAgain'
import { REPLACED, endedText, isReplaced, noAnalysisText, unfinishedText } from '../../results/analysisStatus'
import { AnalyseSweepAgain } from '../../results/RequestAnalysis'
import resultStyles from '../../styles/results.module.css'
import styles from '../../styles/sweepResult.module.css'
import { droppedReading, purgeReading } from './purgeText'
import { type FigureGroup, type SweepFigure, WALK_FORWARD_GROUP, figureGroups } from './sweepFigures'

const DONE = 'done'

function AnalysisFigure({ id, figure }: { id: string; figure: SweepFigure }) {
  const drawn = useFigure(id, figure.name)
  return (
    <figure className={styles.figure}>
      <figcaption>
        <h3>{figure.title}</h3>
        {figure.line && <p>{figure.line}</p>}
      </figcaption>
      {drawn.data === undefined && drawn.isError ? (
        <p role="alert" className={resultStyles.problem}>
          {drawn.error.message}
        </p>
      ) : (
        <>
          <ReadAgain what="The figure" query={drawn} />
          <PlotlyFigure label={figure.title} figure={drawn.data} />
        </>
      )}
    </figure>
  )
}

function PurgeReading({ id }: { id: string }) {
  const report = useReport(id)
  if (report.data === undefined) {
    return report.isError ? (
      <p role="alert" className={resultStyles.problem}>
        {report.error.message}
      </p>
    ) : null
  }
  return (
    <div className={styles.readings}>
      <ReadAgain what="The report" query={report} />
      <p className={resultStyles.note}>{purgeReading(report.data)}</p>
      <p className={resultStyles.note}>{droppedReading(report.data)}</p>
    </div>
  )
}

function Group({ id, group }: { id: string; group: FigureGroup }) {
  return (
    <Card title={group.title} description={group.about}>
      {group.title === WALK_FORWARD_GROUP && <PurgeReading id={id} />}
      {group.figures.length > 0 && (
        <div className={styles.figures}>
          {group.figures.map((figure) => (
            <AnalysisFigure key={figure.name} id={id} figure={figure} />
          ))}
        </div>
      )}
    </Card>
  )
}

function Report({ id, sweep }: { id: string; sweep: Sweep }) {
  const analysis = useAnalysis(id)
  if (analysis.data === undefined) {
    return analysis.isError ? (
      <p role="alert" className={resultStyles.problem}>
        {analysis.error.message}
      </p>
    ) : (
      <p className={resultStyles.note}>Reading the analysis…</p>
    )
  }
  const { status, starts_after_ts: starts, summary, figures } = analysis.data
  const ended = endedText(status, summary)
  if (ended !== null) {
    return (
      <p role="alert" className={resultStyles.problem}>
        {ended}
      </p>
    )
  }
  const unfinished = unfinishedText(status, starts)
  if (unfinished !== null) {
    return <p className={resultStyles.note}>{unfinished}</p>
  }
  if (isReplaced(analysis.data)) {
    return <p className={resultStyles.note}>{REPLACED}</p>
  }
  const failed = summary?.failed ?? []
  const groups = figureGroups(figures, Object.keys(sweep.parameters), sweep.kind === 'walk_forward')
  return (
    <>
      <ReadAgain what="The analysis" query={analysis} />
      {failed.length > 0 && <p className={resultStyles.problem}>A partial report: {failed.join(', ')} failed</p>}
      {groups.map((group) => (
        <Group key={group.title} id={id} group={group} />
      ))}
    </>
  )
}

function absentText(sweepStatus: string) {
  if (ACTIVE.includes(sweepStatus)) {
    return 'The analysis comes when the sweep is done.'
  }
  return sweepStatus === DONE ? noAnalysisText('sweep') : 'This sweep did not finish, so it has no analysis.'
}

function AnalyseAgain({ sweep }: { sweep: Sweep }) {
  const access = useStrategyAccess(sweep.strategy.id)
  const [open, setOpen] = useState(false)
  if (access !== 'owner' || sweep.status !== DONE) {
    return null
  }
  return (
    <>
      <button type="button" aria-haspopup="dialog" onClick={() => setOpen(true)}>
        Analyse again
      </button>
      <Dialog title="Analyse the sweep again" open={open} onClose={() => setOpen(false)}>
        <AnalyseSweepAgain sweep={sweep.id} />
      </Dialog>
    </>
  )
}

export function SweepAnalysis({ sweep }: { sweep: Sweep }) {
  const id = sweep.analysis_id
  return (
    <section aria-label="The analysis" className={styles.stack}>
      <div className={styles.bar}>
        <h2>The worker's analysis</h2>
        {id !== null && (
          <Link to="/analyses/$id" params={{ id }}>
            Open this analysis
          </Link>
        )}
        <AnalyseAgain sweep={sweep} />
      </div>
      {id === null ? <p className={resultStyles.note}>{absentText(sweep.status)}</p> : <Report id={id} sweep={sweep} />}
    </section>
  )
}
