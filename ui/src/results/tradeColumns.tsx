import { useDayEvents } from '../api/queries/results'
import type { TradeRow } from '../api/types'
import { failedFirst } from '../components/ReadFailure'
import type { Column } from '../components/VirtualTable'
import { reasonName } from '../format/reasons'
import { formatNanoPaise, formatRupees } from '../format/rupees'
import { strikeText } from '../format/strike'
import { istDateTime } from '../format/time'
import { UNKNOWN, known } from '../format/unknown'
import { whyOf } from './tradeFilters'
import { shownOr } from './Unknown'

export function money(paise: number | null) {
  return known(paise, formatRupees)
}

export function nano(text: string | null) {
  return known(text, formatNanoPaise)
}

export function instrument(trade: TradeRow) {
  const strike = trade.strike_paise === null ? null : strikeText(trade.strike_paise)
  return [trade.underlying, strike, trade.option_type, trade.expiry].filter((part) => part !== null).join(' ')
}

function Why({ run, trade }: { run: string; trade: TradeRow }) {
  const events = useDayEvents(run, trade.entry_date)
  if (failedFirst(events)) {
    return UNKNOWN
  }
  return events.data ? whyOf(trade, events.data.items) : null
}

const PIN = (left: string, width: string) => ({ left, width })

export const PINNED = ['entry', 'leg', 'side', 'net', 'reason']

export function tradeColumns(run: string): Column<TradeRow>[] {
  return [
    { key: 'entry', header: 'Entry', cell: (trade) => istDateTime(trade.entry_ts), pin: PIN('0rem', '10.5rem') },
    { key: 'leg', header: 'Leg', cell: (trade) => trade.leg + 1, pin: PIN('10.5rem', '3rem') },
    { key: 'side', header: 'Side', text: 'line', cell: (trade) => trade.side, pin: PIN('13.5rem', '3.5rem') },
    { key: 'net', header: 'Net', cell: (trade) => shownOr(trade.net_pnl_nano_paise, formatNanoPaise, trade.unknown, 'net'), pin: PIN('17rem', '7.5rem') },
    {
      key: 'reason',
      header: 'Exit reason',
      text: 'line',
      cell: (trade) => known(trade.exit_reason, reasonName),
      pin: PIN('24.5rem', '8.5rem'),
    },
    { key: 'exit', header: 'Exit', cell: (trade) => shownOr(trade.exit_ts, istDateTime, trade.unknown, 'exit') },
    { key: 'instrument', header: 'Instrument', text: 'line', cell: instrument },
    { key: 'dte', header: 'DTE', cell: (trade) => known(trade.dte, String) },
    { key: 'weekday', header: 'Day', text: 'line', cell: (trade) => trade.weekday },
    { key: 'quantity', header: 'Qty', cell: (trade) => trade.quantity },
    { key: 'entry_price', header: 'Entry price', cell: (trade) => formatRupees(trade.entry_price_paise) },
    { key: 'exit_price', header: 'Exit price', cell: (trade) => shownOr(trade.exit_price_paise, formatRupees, trade.unknown, 'exit') },
    { key: 'gross', header: 'Gross', cell: (trade) => shownOr(trade.gross_pnl_paise, formatRupees, trade.unknown, 'gross') },
    { key: 'spread', header: 'Measured slippage', cell: (trade) => shownOr(trade.spread_slippage_paise, formatRupees, trade.unknown, 'slippage') },
    { key: 'pct', header: '% slippage', cell: (trade) => nano(trade.pct_slippage_nano_paise) },
    { key: 'charges', header: 'Charges', cell: (trade) => shownOr(trade.charges_nano_paise, formatNanoPaise, trade.unknown, 'charges') },
    { key: 'mae', header: 'MAE', cell: (trade) => money(trade.mae_paise) },
    { key: 'mfe', header: 'MFE', cell: (trade) => money(trade.mfe_paise) },
    { key: 'why', header: 'Why', text: 'wrap', cell: (trade) => <Why run={run} trade={trade} /> },
  ]
}
