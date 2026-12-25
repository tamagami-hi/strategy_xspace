import { NO_TRADE_FILTERS, PAGE_ROWS, usePositionPages, usePositions } from '../../api/queries/results'
import type { PositionRow, PositionsPage } from '../../api/types/positions'
import { Card } from '../../components/Card'
import { ReadFailure } from '../../components/ReadFailure'
import { cellParts, partsText } from '../../format/causes'
import { counted } from '../../format/counts'
import { known } from '../../format/unknown'
import resultStyles from '../../styles/results.module.css'
import styles from '../../styles/summary.module.css'
import { PlainTable } from '../PlainTable'
import { tradedOn } from '../works/bucketNames'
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
  return { rows: [...top, ...last], page, read: listed ? every : best.isError ? best : worst }
}

function LeftOut({ unknown }: { unknown: PositionsPage['unknown'] }) {
  if (!unknown || unknown.trades === 0) {
    return null
  }
  const parts = cellParts(unknown.parts, 'net')
  const why = parts.length === 0 ? '' : `: ${partsText(parts)} unknown`
  const [are, their] = unknown.trades === 1 ? ['is', 'its'] : ['are', 'their']
  return (
    <p className={resultStyles.note}>
      {counted(unknown.trades, 'trades')} {are} left out, {their} net profit unknown{why}.
    </p>
  )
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
  const { rows, page, read } = useExtremes(run, view, trades)
  const dated = rows.some((row) => row.dte !== null || row.legs[0].expiry !== null)
  if (page !== undefined && rows.length === 0) {
    return (
      <Card title={TITLE}>
        {page.unknown?.trades ? <LeftOut unknown={page.unknown} /> : <p className={resultStyles.note}>This view has no trade.</p>}
      </Card>
    )
  }
  return (
    <Card title={TITLE}>
      <ReadFailure what={TITLE} query={read} />
      <PlainTable label={TITLE}>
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
                  {dayName(row.entry_date, true)}
                </button>
              </th>
              {dated && <td>{tradedOn(row, page?.dte_basis)}</td>}
              <td data-number>{known(row.net_pnl_nano_paise, (net) => wholeRupees(Number(net) / NANO_PER_PAISE))}</td>
            </tr>
          ))}
        </tbody>
      </PlainTable>
      <LeftOut unknown={page?.unknown} />
    </Card>
  )
}
