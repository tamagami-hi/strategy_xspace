import type { DayRow, Metrics } from '../../api/types'
import { ReturnHistogram } from '../../charts/ReturnHistogram'
import { Card } from '../../components/Card'
import { isGap } from '../../format/dayStatus'
import { known } from '../../format/unknown'
import styles from '../../styles/summary.module.css'
import { TileGrid } from '../Tiles'
import { UnknownDays } from '../Unknown'
import { ChartCard } from '../ChartCard'
import { dayName, wholeRupees } from '../summary/words'
import { type TileBasis, type TileLine, metricTiles } from '../tileViews'

const WORST = 'Worst five days'
const SHOWN = 5
const LINES: readonly TileLine[] = [
  ['var_95', 'One day in 20 loses more than', 'days'],
  ['es_95', 'Those worst days average', 'days'],
  ['worst_day', 'Worst day', 'days'],
]

export function worstDays(days: DayRow[]) {
  return days
    .filter((day): day is DayRow & { net_pnl_paise: number } => day.kept && !isGap(day) && day.net_pnl_paise !== null)
    .toSorted((left, right) => left.net_pnl_paise - right.net_pnl_paise)
    .slice(0, SHOWN)
}

function WorstTable({ days }: { days: DayRow[] }) {
  return (
    <table className={styles.plain} aria-label={WORST}>
      <thead>
        <tr>
          <th>Worst five days</th>
          <th data-number>Net profit</th>
          <th data-number>Worst open loss that day</th>
          <th data-number>Days to expiry</th>
        </tr>
      </thead>
      <tbody>
        {worstDays(days).map((day) => (
          <tr key={day.date}>
            <th scope="row">{`${dayName(day.date)} ${day.date.slice(0, 4)}`}</th>
            <td data-number>{known(day.net_pnl_paise, wholeRupees)}</td>
            <td data-number>{known(day.max_open_loss_paise, wholeRupees)}</td>
            <td data-number>{known(day.dte_nearest, String)}</td>
          </tr>
        ))}
      </tbody>
    </table>
  )
}

export function BadDays({ metrics, days, basis }: { metrics: Metrics; days: DayRow[] | undefined; basis: TileBasis }) {
  return (
    <Card title="Bad days" description="Every trading day counts here, a day without a trade as 0.">
      <TileGrid label="Bad days" views={metricTiles(LINES, metrics, basis)} />
      {days && worstDays(days).length > 0 && <WorstTable days={days} />}
      {days && (
        <ChartCard title="How the days are spread" line="How many days ended at each profit or loss.">
          <ReturnHistogram days={days} capitalPaise={basis.capitalPaise} />
          <UnknownDays days={days} unknown={basis.unknown} />
        </ChartCard>
      )}
    </Card>
  )
}
