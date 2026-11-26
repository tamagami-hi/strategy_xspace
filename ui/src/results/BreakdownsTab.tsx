import { useMemo } from 'react'
import { useBreakdown } from '../api/queries/results'
import type { BreakdownBy, BreakdownRow } from '../api/types'
import { Choose } from '../builder/fields'
import { BreakdownBars } from '../charts/BreakdownBars'
import { ReadFailure } from '../components/ReadFailure'
import { problemsOf } from '../pages/admin/Problems'
import styles from '../styles/results.module.css'
import { useKept } from '../pages/shell/kept'
import { reasonName } from '../format/reasons'
import { formatRupees } from '../format/rupees'
import { partsText, cellParts } from '../format/causes'
import { shownOr } from './Unknown'
import { ChartCard, type ViewCharts, WorkerChart } from './WorkerChart'

const KINDS = [
  ['dte', 'DTE'],
  ['weekday', 'Weekday'],
  ['month', 'Month'],
  ['hour', 'Hour of entry'],
  ['exit_reason', 'Exit reason'],
  ['leg', 'Leg'],
  ['vix_band', 'VIX band'],
] as const

const WORKER_BREAKDOWNS = ['charts_dte_weekday', 'charts_time_of_day', 'charts_leg']

const HEADERS = ['Trades', 'Win rate', 'Net', 'Average win', 'Average loss', 'Max profit', 'Max loss']

function winRate(row: BreakdownRow) {
  return shownOr(row.win_rate, (rate) => `${(rate * 100).toFixed(1)}%`, row.unknown, 'net')
}

function money(row: BreakdownRow, paise: number | null) {
  return shownOr(paise, formatRupees, row.unknown, 'net')
}

function Unbarred({ rows }: { rows: BreakdownRow[] }) {
  const unknown = rows.filter((row) => row.net_pnl_paise === null)
  if (unknown.length === 0) {
    return null
  }
  const parts = cellParts([...new Set(unknown.flatMap((row) => row.unknown ?? []))], 'net')
  const keys = unknown.map((row) => row.key).join(', ')
  const why = parts.length === 0 ? '' : `: ${partsText(parts)} unknown on its trades`
  return <p className={styles.note}>{`No bar for ${keys}, whose net P&L is unknown${why}`}</p>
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
              <td>{money(row, row.net_pnl_paise)}</td>
              <td>{money(row, row.avg_win_paise)}</td>
              <td>{money(row, row.avg_loss_paise)}</td>
              <td>{money(row, row.max_profit_paise)}</td>
              <td>{money(row, row.max_loss_paise)}</td>
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  )
}

function shownKey(by: BreakdownBy, key: string) {
  if (by === 'exit_reason') {
    return reasonName(key)
  }
  return by === 'leg' ? String(Number(key) + 1) : key
}

function named(by: BreakdownBy, rows: BreakdownRow[]) {
  return rows.map((row) => ({ ...row, key: shownKey(by, row.key) }))
}

function inSentence(name: string) {
  return name === name.toUpperCase() || /^[A-Z]{2}/.test(name) ? name : name.toLowerCase()
}

function Rows({ name, by, rows: kept }: { name: string; by: BreakdownBy; rows: BreakdownRow[] }) {
  const rows = useMemo(() => named(by, kept), [by, kept])
  if (rows.length === 0) {
    return <p className={styles.note}>No trades to break down in this view</p>
  }
  return (
    <>
      {by === 'weekday' && (
        <p className={styles.note}>
          NIFTY's expiry moved from Thursday to Tuesday in 2025, so weekday and DTE are confounded.
        </p>
      )}
      <div className={styles.sideBySide}>
        <ChartCard
          title={`Net P&L by ${inSentence(name)}`}
          line="Each bucket's net P&L; the table beside it holds the rest."
        >
          <BreakdownBars name={name} rows={rows} />
          <Unbarred rows={rows} />
        </ChartCard>
        <BreakdownTable name={name} rows={rows} />
      </div>
    </>
  )
}

export function BreakdownsTab({ run, view, charts }: { run: string; view: string; charts: ViewCharts }) {
  const [by, setBy] = useKept<BreakdownBy>(`run:${run}:breakdowns`, 'dte')
  const breakdown = useBreakdown(run, view, by)
  const shown = breakdown.data?.by ?? by
  const name = KINDS.find(([kind]) => kind === shown)?.[1] ?? shown
  return (
    <section aria-label="Breakdowns" className={styles.section}>
      <div className={styles.controls}>
        <Choose label="Break down by" value={by} options={KINDS} onChange={setBy} />
      </div>
      <ReadFailure what="The breakdown" query={breakdown} alone={problemsOf} />
      {breakdown.data && <Rows name={name} by={shown} rows={breakdown.data.rows} />}
      <div className={styles.charts}>
        {WORKER_BREAKDOWNS.map((name) => (
          <WorkerChart key={name} charts={charts} name={name} />
        ))}
      </div>
    </section>
  )
}
