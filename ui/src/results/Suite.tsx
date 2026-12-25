import { useAnalysis } from '../api/queries/analyses'
import { causesOf } from '../format/causes'
import styles from '../styles/results.module.css'
import { drawnName, figureLine, figureTitle } from './analysisLabels'
import { endedText, unfinishedText } from './analysisStatus'
import { FigureBody } from './AnalysisView'
import { ChartCard, NotDrawn, type ViewCharts } from './ChartCard'

const DONE = 'done'
const NONE: string[] = []

export function useSuite(charts: ViewCharts) {
  const id = charts.suite?.analysis_id ?? ''
  const analysis = useAnalysis(id, charts.suite !== null)
  const status = analysis.data?.status ?? charts.suite?.status ?? null
  const done = status === DONE
  return {
    id,
    status,
    done,
    unknown: charts.unknown,
    summary: analysis.data?.summary,
    starts: analysis.data?.starts_after_ts ?? charts.starts,
    figures: done ? (analysis.data?.figures ?? NONE) : NONE,
    tables: done ? (analysis.data?.tables ?? NONE) : NONE,
  }
}

export type Suite = ReturnType<typeof useSuite>

export function inSuite(name: string, figures: readonly string[]) {
  const drawn = drawnName(name, figures)
  return figures.includes(drawn) ? drawn : null
}

export function SuiteNote({ charts, suite, what }: { charts: ViewCharts; suite: Suite; what: string }) {
  if (suite.done) {
    return null
  }
  const waiting = unfinishedText(suite.status, suite.starts)
  if (waiting !== null) {
    return (
      <p className={styles.note}>
        {what} from the full analysis of this view: {waiting}
      </p>
    )
  }
  const ended = endedText(suite.status, suite.summary)
  return (
    <>
      <p className={styles.note}>
        {what} from the full analysis of this view{ended === null ? ', which has not been worked out.' : `. ${ended}`}
      </p>
      <NotDrawn charts={charts} />
    </>
  )
}

export function SuiteFigures({ suite, names, quiet = false }: { suite: Suite; names: readonly string[]; quiet?: boolean }) {
  const drawn = names.flatMap((name) => inSuite(name, suite.figures) ?? [])
  if (drawn.length === 0) {
    const cause = suite.done && !quiet ? causesOf(suite.unknown, 'net_pnl') : null
    return cause === null ? null : <p className={styles.note}>Not drawn: {cause}</p>
  }
  return (
    <div className={styles.figures}>
      {drawn.map((name) => (
        <ChartCard key={name} title={figureTitle(name)} line={figureLine(name)}>
          <FigureBody id={suite.id} name={name} />
        </ChartCard>
      ))}
    </div>
  )
}
