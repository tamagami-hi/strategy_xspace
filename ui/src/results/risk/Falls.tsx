import type { DayRow, Metrics } from '../../api/types'
import { dailyCurve, drawnPart } from '../../charts/curve'
import { Card } from '../../components/Card'
import { countText } from '../../format/counts'
import { known } from '../../format/unknown'
import { LineChart, underwater } from '../Charts'
import { PlainTable } from '../PlainTable'
import { TileGrid, metricOf } from '../Tiles'
import { CurveStops } from '../Unknown'
import { ChartCard } from '../ChartCard'
import { FROM_THE_START, dayName, wholeRupees } from '../summary/words'
import { type TileBasis, type TileLine, metricTiles } from '../tileViews'

const DEEPEST = 'Five deepest falls'
const ABOUT = 'A fall starts when the profit drops from its best so far, and ends when that is won back.'
const LINES: readonly TileLine[] = [
  ['longest_drawdown', 'Longest fall', 'days'],
  ['time_under_water', 'Share of days spent below the best so far', 'days'],
  ['intraday_worst', 'Worst open loss inside one day', 'days'],
  ['intraday_max_drawdown', 'Biggest fall counting every moment', 'seconds'],
]

interface Fall {
  depth: number
  start?: string | null
  trough?: string | null
  recovery?: string | null
  trading_days?: number
}

function fullDay(date: string) {
  return `${dayName(date)} ${date.slice(0, 4)}`
}

function fallsOf(metrics: Metrics): Fall[] {
  const value: unknown = metricOf(metrics, 'drawdowns_top5')?.value
  return Array.isArray(value) ? value.filter((each): each is Fall => typeof each?.depth === 'number') : []
}

function FallsTable({ falls }: { falls: Fall[] }) {
  return (
    <PlainTable label={DEEPEST}>
      <thead>
        <tr>
          <th>Fall</th>
          <th>Began</th>
          <th>Lowest on</th>
          <th>Won back by</th>
          <th data-number>Trading days, start to end</th>
        </tr>
      </thead>
      <tbody>
        {falls.map((fall) => (
          <tr key={`${fall.start}-${fall.trough}`}>
            <th scope="row" data-amount>
              {wholeRupees(-fall.depth)}
            </th>
            <td>{fall.start ? fullDay(fall.start) : FROM_THE_START}</td>
            <td>{known(fall.trough ?? null, fullDay)}</td>
            <td>{fall.recovery ? fullDay(fall.recovery) : 'not yet'}</td>
            <td data-number>{known(fall.trading_days ?? null, countText)}</td>
          </tr>
        ))}
      </tbody>
    </PlainTable>
  )
}

function Below({ days, basis }: { days: DayRow[]; basis: TileBasis }) {
  const points = dailyCurve(days)
  const values = drawnPart(points).map((point) => point.equity_paise)
  return (
    <ChartCard title="Below the best so far" line="How far the profit stood below its best, day by day. At the top line it is at its best.">
      <LineChart label="Below the best so far" values={underwater(values)} caption={false} />
      <CurveStops curve={{ points }} unknown={basis.unknown} />
    </ChartCard>
  )
}

export function Falls({ metrics, days, basis }: { metrics: Metrics; days: DayRow[] | undefined; basis: TileBasis }) {
  const falls = fallsOf(metrics)
  return (
    <Card title="How far it fell" description={ABOUT}>
      {falls.length > 0 && <FallsTable falls={falls} />}
      <TileGrid label="How far it fell" views={metricTiles(LINES, metrics, basis)} />
      {days && <Below days={days} basis={basis} />}
    </Card>
  )
}
