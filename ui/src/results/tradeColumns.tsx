import { isGone } from '../api/gone'
import { useDayEvents } from '../api/queries/results'
import type { DteBasis, TradeRow } from '../api/types'
import { failedFirst } from '../components/ReadFailure'
import type { Column } from '../components/VirtualTable'
import { reasonName } from '../format/reasons'
import { formatNanoPaise, formatRupees } from '../format/rupees'
import { strikeText } from '../format/strike'
import { istDateTime } from '../format/time'
import { UNKNOWN, known } from '../format/unknown'
import { CandleCell } from './TradeCandle'
import { dteHeader, dteRem } from './dteHeader'
import { whyOf } from './tradeFilters'
import { TRIAL_NOT_LOGGED } from './trialNotes'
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

function Why({ run, trade, trial }: { run: string; trade: TradeRow; trial: boolean }) {
  const events = useDayEvents(run, trade.entry_date)
  if (failedFirst(events)) {
    return trial && isGone(events.error) ? TRIAL_NOT_LOGGED : UNKNOWN
  }
  return events.data ? whyOf(trade, events.data.items) : null
}

export const PINNED = ['entry', 'leg', 'side', 'net', 'reason']

function candleColumns(): Column<TradeRow>[] {
  return [
    { key: 'entry_candle', header: 'Entry candle', rem: 17, text: 'wrap', cell: (trade) => <CandleCell candle={trade.entry_candle} /> },
    { key: 'exit_candle', header: 'Exit candle', rem: 17, text: 'wrap', cell: (trade) => <CandleCell candle={trade.exit_candle} /> },
  ]
}

export function isCandleTrade(trade: TradeRow) {
  return trade.entry_candle !== undefined
}

export function tradeColumns(run: string, candles = false, basis?: DteBasis, trial = false): Column<TradeRow>[] {
  return [
    { key: 'entry', header: 'Entry', rem: 10.5, cell: (trade) => istDateTime(trade.entry_ts), pinned: true },
    { key: 'leg', header: 'Leg', rem: 3, cell: (trade) => trade.leg + 1, pinned: true },
    { key: 'side', header: 'Side', rem: 3.5, text: 'line', cell: (trade) => trade.side, pinned: true },
    { key: 'net', header: 'Net', rem: 9, cell: (trade) => shownOr(trade.net_pnl_nano_paise, formatNanoPaise, trade.unknown, 'net'), pinned: true },
    {
      key: 'reason',
      header: 'Exit reason',
      rem: 8.5,
      text: 'line',
      cell: (trade) => known(trade.exit_reason, reasonName),
      pinned: true,
    },
    { key: 'position', header: 'Position', rem: 6.5, cell: (trade) => known(trade.position ?? null, String) },
    { key: 'exit', header: 'Exit', rem: 10, cell: (trade) => shownOr(trade.exit_ts, istDateTime, trade.unknown, 'exit') },
    { key: 'instrument', header: 'Instrument', rem: 15.5, text: 'line', cell: instrument },
    { key: 'dte', header: dteHeader(basis), rem: dteRem(basis), cell: (trade) => known(trade.dte, String) },
    { key: 'weekday', header: 'Day', rem: 4, text: 'line', cell: (trade) => trade.weekday },
    { key: 'quantity', header: 'Qty', rem: 4.5, cell: (trade) => trade.quantity },
    { key: 'entry_price', header: 'Entry price', rem: 8, cell: (trade) => formatRupees(trade.entry_price_paise) },
    { key: 'exit_price', header: 'Exit price', rem: 8, cell: (trade) => shownOr(trade.exit_price_paise, formatRupees, trade.unknown, 'exit') },
    ...(candles ? candleColumns() : []),
    { key: 'gross', header: 'Gross', rem: 9, cell: (trade) => shownOr(trade.gross_pnl_paise, formatRupees, trade.unknown, 'gross') },
    { key: 'spread', header: 'Measured slippage', rem: 9, cell: (trade) => shownOr(trade.spread_slippage_paise, formatRupees, trade.unknown, 'slippage') },
    { key: 'pct', header: '% slippage', rem: 6, cell: (trade) => nano(trade.pct_slippage_nano_paise) },
    { key: 'charges', header: 'Charges', rem: 7.5, cell: (trade) => shownOr(trade.charges_nano_paise, formatNanoPaise, trade.unknown, 'charges') },
    { key: 'mae', header: 'MAE', rem: 8.5, cell: (trade) => money(trade.mae_paise) },
    { key: 'mfe', header: 'MFE', rem: 8.5, cell: (trade) => money(trade.mfe_paise) },
    { key: 'why', header: 'Why', rem: 20, text: 'wrap', cell: (trade) => <Why run={run} trade={trade} trial={trial} /> },
  ]
}
