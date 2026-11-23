import { Link } from '@tanstack/react-router'
import { useMetrics } from '../../api/queries/results'
import type { RunSummary } from '../../api/types/runs'
import styles from '../../styles/home.module.css'
import { type Figure, GROSS, NET, TRADES, figureOf, isUnknown } from './figures'

const EMPTY = 'No finished run yet. Set up a run of one of your strategies, and its result leads here.'

function FigureView({ figure }: { figure: Figure }) {
  return (
    <div role="group" aria-label={figure.label} className={styles.figure}>
      <span className={styles.figureLabel}>{figure.label}</span>
      <span className={styles.figureValue} data-tone={figure.tone}>
        {figure.value}
      </span>
    </div>
  )
}

function unknownWhy(unknown: boolean, reading: boolean, causes: string[]) {
  if (!unknown) {
    return null
  }
  if (reading) {
    return 'Reading why the net is unknown…'
  }
  return causes.length > 0 ? `Net is unknown: ${causes.join('; ')}` : null
}

function Latest({ run }: { run: RunSummary & { metrics: NonNullable<RunSummary['metrics']> } }) {
  const unknown = isUnknown(run.metrics, 'net_pnl')
  const detail = useMetrics(run.id, 'base', unknown)
  const net = figureOf(NET, run.metrics, detail.data?.unknown)
  const figures = [figureOf(GROSS, run.metrics), net, figureOf(TRADES, run.metrics)]
  const why = unknownWhy(unknown, detail.isPending, net.more)
  return (
    <>
      <Link to="/runs/$id" params={{ id: run.id }} className={styles.heroName}>
        {run.name}
      </Link>
      <p className={styles.heroNote}>
        {run.strategy.name}, version {run.strategy.version}
      </p>
      <div className={styles.figures}>
        {figures.map((figure) => (
          <FigureView key={figure.label} figure={figure} />
        ))}
      </div>
      <p className={styles.heroNote}>{net.basis}</p>
      {why !== null && (
        <p className={styles.heroNote} data-tone="unknown">
          {why}
        </p>
      )}
      <div className={styles.heroActions}>
        <Link to="/runs/$id" params={{ id: run.id }} data-variant="primary">
          Open the result
        </Link>
      </div>
    </>
  )
}

export function LatestResult({ runs }: { runs: RunSummary[] }) {
  const latest = runs.find((run) => run.status === 'done' && run.metrics !== null)
  return (
    <section className={styles.hero} aria-labelledby="latest-result">
      <h2 id="latest-result" className={styles.heroLabel}>
        Your latest result
      </h2>
      {latest?.metrics ? (
        <Latest run={{ ...latest, metrics: latest.metrics }} />
      ) : (
        <>
          <p className={styles.heroNote}>{EMPTY}</p>
          <div className={styles.heroActions}>
            <Link to="/runs/new" search={{ strategy: '' }} data-variant="primary">
              Set up a run
            </Link>
          </div>
        </>
      )}
    </section>
  )
}
