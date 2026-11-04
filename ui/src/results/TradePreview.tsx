import { NO_TRADE_FILTERS, tradesQuery, useTrades } from '../api/queries/results'
import { partOf } from '../format/counts'
import { formatRupees } from '../format/rupees'
import { istDateTime } from '../format/time'
import { FailedRead } from '../components/FailedRead'
import styles from '../styles/results.module.css'
import { instrument, nano } from './tradeColumns'

export const PREVIEW_TRADES = 20

export function previewQuery(view: string) {
  return tradesQuery(view, NO_TRADE_FILTERS, null, PREVIEW_TRADES)
}

export function TradePreview({ run, view, onAll }: { run: string; view: string; onAll: () => void }) {
  const trades = useTrades(run, previewQuery(view), true)
  const page = trades.data
  return (
    <section aria-label="Trades" className={styles.trades}>
      <h3>Trades</h3>
      <FailedRead what="The trades" error={trades.error} />
      {page && (
        <p className={styles.sample}>
          The first {partOf(page.items.length, page.total ?? page.items.length, 'trades')}
        </p>
      )}
      <div className={styles.wide}>
        <table className={styles.table}>
          <thead>
            <tr>
              {['Entry', 'Leg', 'Instrument', 'Side', 'Entry price', 'Net', 'Exit reason'].map((name) => (
                <th key={name}>{name}</th>
              ))}
            </tr>
          </thead>
          <tbody>
            {(page?.items ?? []).map((trade) => (
              <tr key={trade.trade_id}>
                <td>{istDateTime(trade.entry_ts)}</td>
                <td>{trade.leg + 1}</td>
                <td>{instrument(trade)}</td>
                <td>{trade.side}</td>
                <td>{formatRupees(trade.entry_price_paise)}</td>
                <td>{nano(trade.net_pnl_nano_paise)}</td>
                <td>{trade.exit_reason ?? ''}</td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
      <div>
        <button type="button" onClick={onAll}>
          All trades
        </button>
      </div>
    </section>
  )
}
