import { isFirstRead } from '../../api/queries/firstRead'
import { useSlippage } from '../../api/queries/results'
import { Card } from '../../components/Card'
import { ReadFailure } from '../../components/ReadFailure'
import styles from '../../styles/results.module.css'
import { SLIPPAGE_UNSET, TileGrid } from '../Tiles'
import { SlippageCharts } from './SlippageCharts'
import { HourTable, LegTable, WorstTable } from './SlippageTables'
import { delayText, slippageTiles } from './slippageTiles'

const ABOUT =
  'What each fill actually met against its seen price under this view: the spread it crossed at its decision second, plus the delay until it filled.'

export function SlippageSection({ run, view, delay }: { run: string; view: string; delay: number }) {
  const read = useSlippage(run, view)
  const analysis = read.data?.slippage
  return (
    <Card title="Slippage, fill by fill" description={ABOUT} level={3}>
      <ReadFailure what="The slippage analysis" query={read} />
      {isFirstRead(read) && <p className={styles.note}>Reading the fills…</p>}
      {analysis && <p className={styles.note}>{delayText(analysis.fill_delays, delay)}</p>}
      {analysis && analysis.total.n === 0 && <p className={styles.note}>No fill in this view to measure</p>}
      {analysis && analysis.total.n > 0 && (
        <>
          {analysis.labels
            .filter((label) => label !== SLIPPAGE_UNSET)
            .map((line) => (
              <p key={line} className={styles.note}>
                {line}
              </p>
            ))}
          <TileGrid label="Slippage" views={slippageTiles(analysis)} />
          <SlippageCharts analysis={analysis} />
          <h4 className={styles.subhead}>By leg and side</h4>
          <LegTable rows={analysis.by_leg} />
          <h4 className={styles.subhead}>By time of day</h4>
          <HourTable rows={analysis.by_hour} />
          <h4 className={styles.subhead}>The worst fills</h4>
          <WorstTable rows={analysis.worst} />
        </>
      )}
    </Card>
  )
}
