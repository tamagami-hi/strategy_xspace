import type { DteBasis } from '../../api/types'
import type { PositionRow } from '../../api/types/positions'
import type { Column } from '../../components/VirtualTable'
import { ChevronDownIcon } from '../../components/icons'
import { spanText } from '../../format/duration'
import { vixText } from '../../format/numbers'
import { formatNanoPaise, formatRupees } from '../../format/rupees'
import { istDateTime } from '../../format/time'
import { known } from '../../format/unknown'
import styles from '../../styles/trades.module.css'
import { shownOr } from '../Unknown'
import { nano } from '../tradeColumns'
import { bucketName, closedBy } from '../works/bucketNames'
import { type Listed, idOf } from './tradeRows'

export const WHOLE_PINNED = ['entered', 'net']

function Entered({ trade, open, onOpen }: { trade: PositionRow; open: boolean; onOpen: (id: number) => void }) {
  const at = istDateTime(trade.entry_ts)
  return (
    <button
      type="button"
      className={styles.entered}
      aria-expanded={open}
      aria-label={`${at}, ${open ? 'hide' : 'show'} its legs`}
      onClick={() => onOpen(idOf(trade))}
    >
      <ChevronDownIcon />
      {at}
    </button>
  )
}

export function wholeColumns(
  basis: DteBasis | undefined,
  open: readonly number[],
  onOpen: (id: number) => void,
): Column<Listed>[] {
  const of = (cell: (trade: PositionRow) => ReturnType<Column<Listed>['cell']>) => (row: Listed) => cell(row.trade)
  return [
    {
      key: 'entered',
      header: 'Entered',
      rem: 12.5,
      pinned: true,
      cell: of((trade) => <Entered trade={trade} open={open.includes(idOf(trade))} onOpen={onOpen} />),
    },
    {
      key: 'net',
      header: 'Net profit',
      rem: 9,
      pinned: true,
      cell: of((trade) => shownOr(trade.net_pnl_nano_paise, formatNanoPaise, trade.unknown, 'net')),
    },
    { key: 'closed', header: 'How it closed', rem: 17, text: 'wrap', cell: of((trade) => (trade.exit_reasons.length === 0 ? known(null, String) : closedBy(trade.exit_reasons))) },
    { key: 'exit', header: 'Left', rem: 10, cell: of((trade) => shownOr(trade.exit_ts, istDateTime, trade.unknown, 'exit')) },
    { key: 'held', header: 'Time held', rem: 7, cell: of((trade) => known(trade.holding_seconds, spanText)) },
    { key: 'dte', header: 'Traded on', rem: 11, text: 'line', cell: of((trade) => (trade.dte === null ? 'no expiry' : bucketName('dte', String(trade.dte), basis))) },
    { key: 'weekday', header: 'Weekday', rem: 7, text: 'line', cell: of((trade) => bucketName('weekday', trade.weekday)) },
    { key: 'underlying', header: 'Underlying', rem: 7.5, text: 'line', cell: of((trade) => trade.underlying) },
    { key: 'legs', header: 'Legs', rem: 4, cell: of((trade) => trade.legs.length) },
    { key: 'vix', header: 'India VIX', rem: 5.5, cell: of((trade) => known(trade.vix_entry_x100, vixText)) },
    { key: 'gross', header: 'Before charges', rem: 9, cell: of((trade) => shownOr(trade.gross_pnl_paise, formatRupees, trade.unknown, 'gross')) },
    { key: 'spread', header: 'Slippage met', rem: 9, cell: of((trade) => shownOr(trade.spread_slippage_paise, formatRupees, trade.unknown, 'slippage')) },
    { key: 'pct', header: 'Slippage charged', rem: 9, cell: of((trade) => nano(trade.pct_slippage_nano_paise)) },
    { key: 'charges', header: 'Charges', rem: 8, cell: of((trade) => shownOr(trade.charges_nano_paise, formatNanoPaise, trade.unknown, 'charges')) },
  ]
}
