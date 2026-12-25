import { usePositions } from '../../api/queries/results'
import type { PositionRow } from '../../api/types/positions'
import { Card } from '../../components/Card'
import { ReadFailure } from '../../components/ReadFailure'
import { known } from '../../format/unknown'
import styles from '../../styles/summary.module.css'
import { expiryName } from './expiryName'
import { dayName, wholeRupees } from './words'

const NANO_PER_PAISE = 1e9
const TITLE = 'Best and worst trades'
const BEST = 'sort=net_pnl&order=desc&limit=2'
const WORST = 'sort=net_pnl&order=asc&limit=1'

function idOf(row: PositionRow) {
  return row.legs[0].trade_id
}

export function BestWorst({ run, view, onOpen }: { run: string; view: string; onOpen: (date: string) => void }) {
  const best = usePositions(run, view, BEST)
  const worst = usePositions(run, view, WORST)
  const top = best.data?.items ?? []
  const last = (worst.data?.items ?? []).filter((row) => !top.some((each) => idOf(each) === idOf(row)))
  const rows = [...top, ...last].filter((row) => row.net_pnl_nano_paise !== null)
  const dated = rows.some((row) => row.dte !== null)
  return (
    <Card title={TITLE}>
      <ReadFailure what="The best trades" query={best} />
      <ReadFailure what="The worst trade" query={worst} />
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
              {dated && <td>{known(row.dte, (dte) => expiryName(String(dte), best.data?.dte_basis))}</td>}
              <td data-number>{known(row.net_pnl_nano_paise, (net) => wholeRupees(Number(net) / NANO_PER_PAISE))}</td>
            </tr>
          ))}
        </tbody>
      </table>
    </Card>
  )
}
