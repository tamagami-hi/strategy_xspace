import { useState } from 'react'
import { type TradeFilters, tradesQuery, useTrades } from '../api/queries/results'
import { Chips } from '../builder/fields'
import { DTES, WEEKDAYS } from '../builder/draft'
import { formatNanoPaise, formatRupees } from '../format/rupees'
import { istTime } from '../format/time'
import styles from '../styles/results.module.css'
import { valueText } from './Tiles'

function money(paise: number | null) {
  return paise === null ? '' : formatRupees(paise)
}

function nano(text: string | null) {
  return text === null ? '' : formatNanoPaise(text)
}

export function TradeTable({ run, view }: { run: string; view: string }) {
  const [filters, setFilters] = useState<TradeFilters>({ dte: [], weekdays: [] })
  const [cursors, setCursors] = useState<string[]>([])
  const cursor = cursors.at(-1) ?? null
  const trades = useTrades(run, tradesQuery(view, filters, cursor), true)
  const choose = (patch: Partial<TradeFilters>) => {
    setCursors([])
    setFilters((current) => ({ ...current, ...patch }))
  }
  const page = trades.data
  return (
    <section aria-label="Trades" className={styles.trades}>
      <h3>Trades</h3>
      <Chips label="DTE" all={DTES} chosen={filters.dte} onChange={(dte) => choose({ dte })} />
      <Chips label="Weekday" all={WEEKDAYS} chosen={filters.weekdays} onChange={(weekdays) => choose({ weekdays })} />
      {page && (
        <p className={styles.sample}>
          The filter keeps {page.total ?? page.items.length} trades: win rate {valueText(page.metrics.win_rate)}, average
          win {valueText(page.metrics.avg_win)}, average loss {valueText(page.metrics.avg_loss)}
        </p>
      )}
      <table className={styles.table}>
        <thead>
          <tr>
            {['Entry', 'Exit', 'Leg', 'Option', 'Strike', 'DTE', 'Day', 'Side', 'Qty', 'Entry price', 'Exit price', 'Gross', 'Charges', 'Net', 'Exit reason'].map(
              (name) => (
                <th key={name}>{name}</th>
              ),
            )}
          </tr>
        </thead>
        <tbody>
          {(page?.items ?? []).map((trade) => (
            <tr key={trade.trade_id}>
              <td>{istTime(trade.entry_ts)}</td>
              <td>{trade.exit_ts === null ? '' : istTime(trade.exit_ts)}</td>
              <td>{trade.leg + 1}</td>
              <td>{trade.option_type}</td>
              <td>{formatRupees(trade.strike_paise)}</td>
              <td>{trade.dte}</td>
              <td>{trade.weekday}</td>
              <td>{trade.side}</td>
              <td>{trade.quantity}</td>
              <td>{formatRupees(trade.entry_price_paise)}</td>
              <td>{money(trade.exit_price_paise)}</td>
              <td>{money(trade.gross_pnl_paise)}</td>
              <td>{nano(trade.charges_nano_paise)}</td>
              <td>{nano(trade.net_pnl_nano_paise)}</td>
              <td>{trade.exit_reason ?? ''}</td>
            </tr>
          ))}
        </tbody>
      </table>
      <div className={styles.paging}>
        {cursors.length > 0 && (
          <button type="button" onClick={() => setCursors(cursors.slice(0, -1))}>
            Previous page
          </button>
        )}
        {page?.next_cursor && (
          <button type="button" onClick={() => setCursors([...cursors, page.next_cursor ?? ''])}>
            Next page
          </button>
        )}
      </div>
    </section>
  )
}
