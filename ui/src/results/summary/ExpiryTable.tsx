import { useBreakdown } from '../../api/queries/results'
import type { BreakdownRow, DteBasis, Metrics } from '../../api/types'
import { Card } from '../../components/Card'
import { ReadFailure } from '../../components/ReadFailure'
import { UNKNOWN, known } from '../../format/unknown'
import resultStyles from '../../styles/results.module.css'
import styles from '../../styles/summary.module.css'
import { metricOf } from '../Tiles'
import { expiryName } from './expiryName'
import { numberIn, percentOf, wholeRupees } from './words'

const EXPIRY_AND_BEFORE = ['0', '1']
const MOST_ROWS = 7
const HEADERS = ['Trades', 'Won', 'Average trade', 'Net profit']

interface Line {
  name: string
  trades: number | null
  won: number | null
  average: number | null
  net: number | null
  dte?: string
}

function lineOf(row: BreakdownRow, basis: DteBasis | undefined): Line {
  return {
    name: expiryName(row.key, basis),
    trades: row.trades,
    won: row.win_rate,
    average: row.net_pnl_paise === null ? null : row.net_pnl_paise / row.trades,
    net: row.net_pnl_paise,
    dte: row.key === UNKNOWN ? undefined : row.key,
  }
}

function whole(metrics: Metrics, name: string): Line {
  const numberAt = (key: string) => {
    const value: unknown = metricOf(metrics, key)?.value
    return numberIn(value) ? value : null
  }
  return {
    name,
    trades: numberAt('trades'),
    won: numberAt('win_rate'),
    average: numberAt('expectancy_trade'),
    net: numberAt('net_pnl'),
  }
}

function Row({ line, onOpen }: { line: Line; onOpen: (dte: string) => void }) {
  const { name, trades, won, average, net, dte } = line
  return (
    <tr>
      <th scope="row">
        {dte === undefined ? (
          name
        ) : (
          <button type="button" className={styles.open} onClick={() => onOpen(dte)}>
            {name}
          </button>
        )}
      </th>
      <td data-number>{known(trades, String)}</td>
      <td data-number>{known(won, (share) => percentOf(share, 0))}</td>
      <td data-number>{known(average, wholeRupees)}</td>
      <td data-number>{known(net, wholeRupees)}</td>
    </tr>
  )
}

export function ExpiryTable({
  run,
  view,
  metrics,
  onOpen,
}: {
  run: string
  view: string
  metrics: Metrics
  onOpen: (dte: string) => void
}) {
  const breakdown = useBreakdown(run, view, 'dte', 'positions')
  const rows = breakdown.data?.rows ?? []
  if (breakdown.data !== undefined && rows.every((row) => row.key === UNKNOWN)) {
    return null
  }
  const pair = rows.length > 0 && rows.every((row) => EXPIRY_AND_BEFORE.includes(row.key))
  const title = pair && rows.length > 1 ? 'Expiry day against the day before' : 'By days to expiry'
  const shown = rows.slice(0, MOST_ROWS)
  return (
    <Card title={title}>
      <ReadFailure what="The trades by days to expiry" query={breakdown} />
      <table className={styles.plain} aria-label={title}>
        <thead>
          <tr>
            <th>Traded on</th>
            {HEADERS.map((header) => (
              <th key={header} data-number>
                {header}
              </th>
            ))}
          </tr>
        </thead>
        <tbody>
          {shown.map((row) => (
            <Row key={row.key} line={lineOf(row, breakdown.data?.dte_basis)} onOpen={onOpen} />
          ))}
          {rows.length > 1 && <Row line={whole(metrics, pair ? 'Both' : 'All')} onOpen={onOpen} />}
        </tbody>
      </table>
      {rows.length > shown.length && (
        <p className={resultStyles.note}>The other {rows.length - shown.length} are in When it works.</p>
      )}
    </Card>
  )
}
