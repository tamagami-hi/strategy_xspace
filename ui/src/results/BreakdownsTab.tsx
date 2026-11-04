import { useState } from 'react'
import { ApiError } from '../api/client'
import { useBreakdown } from '../api/queries/results'
import type { BreakdownBy, BreakdownRow } from '../api/types'
import { Choose } from '../builder/fields'
import { BreakdownBars } from '../charts/BreakdownBars'
import { Problems } from '../pages/admin/Problems'
import styles from '../styles/results.module.css'
import { money } from './tradeColumns'

const KINDS = [
  ['dte', 'DTE'],
  ['weekday', 'Weekday'],
  ['month', 'Month'],
  ['hour', 'Hour of entry'],
  ['exit_reason', 'Exit reason'],
  ['leg', 'Leg'],
  ['vix_band', 'VIX band'],
] as const

const HEADERS = ['Trades', 'Win rate', 'Net', 'Average win', 'Average loss', 'Max profit', 'Max loss']

function winRate(row: BreakdownRow) {
  return row.win_rate === null ? '' : `${(row.win_rate * 100).toFixed(1)}%`
}

function BreakdownTable({ name, rows }: { name: string; rows: BreakdownRow[] }) {
  return (
    <div className={styles.wide}>
      <table aria-label={`By ${name}`} className={styles.table}>
        <thead>
          <tr>
            {[name, ...HEADERS].map((header) => (
              <th key={header}>{header}</th>
            ))}
          </tr>
        </thead>
        <tbody>
          {rows.map((row) => (
            <tr key={row.key}>
              <td>{row.key}</td>
              <td>{row.trades}</td>
              <td>{winRate(row)}</td>
              <td>{money(row.net_pnl_paise)}</td>
              <td>{money(row.avg_win_paise)}</td>
              <td>{money(row.avg_loss_paise)}</td>
              <td>{money(row.max_profit_paise)}</td>
              <td>{money(row.max_loss_paise)}</td>
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  )
}

function Rows({ name, by, rows }: { name: string; by: BreakdownBy; rows: BreakdownRow[] }) {
  if (rows.length === 0) {
    return <p className={styles.note}>No trades to break down in this view</p>
  }
  return (
    <>
      {by === 'weekday' && (
        <p className={styles.note}>NIFTY's expiry moved from Thursday to Tuesday in 2025, so weekday and DTE are confounded.</p>
      )}
      <BreakdownBars name={name} rows={rows} />
      <BreakdownTable name={name} rows={rows} />
    </>
  )
}

export function BreakdownsTab({ run, view }: { run: string; view: string }) {
  const [by, setBy] = useState<BreakdownBy>('dte')
  const breakdown = useBreakdown(run, view, by)
  const name = KINDS.find(([kind]) => kind === by)?.[1] ?? by
  const notServed = breakdown.error instanceof ApiError && breakdown.error.status === 404
  return (
    <section aria-label="Breakdowns" className={styles.trades}>
      <h3>Breakdowns</h3>
      <div className={styles.controls}>
        <Choose label="Break down by" value={by} options={KINDS} onChange={setBy} />
      </div>
      {notServed ? <p className={styles.note}>Breakdowns are not served yet</p> : <Problems error={breakdown.error} />}
      {breakdown.data && <Rows name={name} by={by} rows={breakdown.data.rows} />}
    </section>
  )
}
