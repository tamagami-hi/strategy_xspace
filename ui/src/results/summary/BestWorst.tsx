import { NO_TRADE_FILTERS, PAGE_ROWS, usePositionPages, usePositions } from '../../api/queries/results'
import type { PositionRow, PositionsPage } from '../../api/types/positions'
import { Card } from '../../components/Card'
import { ReadFailure } from '../../components/ReadFailure'
import { known } from '../../format/unknown'
import styles from '../../styles/summary.module.css'
import { expiryName } from './expiryName'
import { dayName, wholeRupees } from './words'

const NANO_PER_PAISE = 1e9
const TITLE = 'Best and worst trades'
const BEST_SHOWN = 2
const BEST = `sort=net_pnl&order=desc&limit=${BEST_SHOWN}`
const WORST = 'sort=net_pnl&order=asc&limit=1'

function idOf(row: PositionRow) {
  return row.legs[0].trade_id
}

function bestFirst(page: PositionsPage | undefined) {
  const known = (page?.items ?? []).filter((row) => row.net_pnl_nano_paise !== null)
  return known.toSorted((left, right) => Number(right.net_pnl_nano_paise) - Number(left.net_pnl_nano_paise))
}

function useExtremes(run: string, view: string, trades: number | null) {
  const listed = trades !== null && trades <= PAGE_ROWS
  const every = usePositionPages(run, view, NO_TRADE_FILTERS, listed)
  const best = usePositions(run, view, BEST, !listed)
  const worst = usePositions(run, view, WORST, !listed)
  const page = listed ? every.data?.pages.at(0) : best.data
  const ranked = bestFirst(page)
  const top = ranked.slice(0, BEST_SHOWN)
  const last = (listed ? ranked.slice(-1) : bestFirst(worst.data)).filter((row) => !top.some((each) => idOf(each) === idOf(row)))
  return { rows: [...top, ...last], dteBasis: page?.dte_basis, read: listed ? every : best.isError ? best : worst }
}

export function BestWorst({
  run,
  view,
  trades,
  onOpen,
}: {
  run: string
  view: string
  trades: number | null
  onOpen: (date: string) => void
}) {
  const { rows, dteBasis, read } = useExtremes(run, view, trades)
  const dated = rows.some((row) => row.dte !== null)
  return (
    <Card title={TITLE}>
      <ReadFailure what={TITLE} query={read} />
      <table className={styles.plain} aria-label={TITLE}>
        <thead>
          <tr>
            <th>Date</th>
            {dated && <th>Traded on</th>}
            <th data-number>Net profit</th>
          </tr>
        </thead>
        <tbody>
          {rows.map((row) => (
            <tr key={idOf(row)}>
              <th scope="row">
                <button type="button" className={styles.open} onClick={() => onOpen(row.entry_date)}>
                  {dayName(row.entry_date)} {row.entry_date.slice(0, 4)}
                </button>
              </th>
              {dated && <td>{known(row.dte, (dte) => expiryName(String(dte), dteBasis))}</td>}
              <td data-number>{known(row.net_pnl_nano_paise, (net) => wholeRupees(Number(net) / NANO_PER_PAISE))}</td>
            </tr>
          ))}
        </tbody>
      </table>
    </Card>
  )
}
