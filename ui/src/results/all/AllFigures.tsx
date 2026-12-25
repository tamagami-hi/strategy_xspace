import type { ReactNode } from 'react'
import { useReport } from '../../api/queries/analyses'
import type { Metrics } from '../../api/types'
import { countedNote, tradeUnit } from '../../format/positions'
import { ReadFailure } from '../../components/ReadFailure'
import styles from '../../styles/results.module.css'
import { SuiteNote, useSuite } from '../Suite'
import type { ViewCharts } from '../ChartCard'
import type { TileBasis } from '../tileViews'
import { FigureList } from './FigureList'
import { figureGroups, nothingToShow } from './rows'

export function AllFigures({
  run,
  metrics,
  basis,
  charts,
  children,
}: {
  run: string
  metrics: Metrics | undefined
  basis: TileBasis
  charts: ViewCharts
  children: ReactNode
}) {
  const suite = useSuite(charts)
  const report = useReport(suite.id, suite.done)
  const items = report.data?.items ?? {}
  return (
    <section aria-label="All figures" className={styles.section}>
      <SuiteNote charts={charts} suite={suite} what="More figures come" />
      <ReadFailure what="The report" query={report} />
      <FigureList run={run} groups={figureGroups(metrics, basis, items)} empty={nothingToShow(items)} note={countedNote(tradeUnit(metrics))} />
      {children}
    </section>
  )
}
