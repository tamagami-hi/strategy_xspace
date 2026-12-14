import { useId, useMemo, useState } from 'react'
import { useTable } from '../api/queries/analyses'
import type { TableRow, TableValue } from '../api/types/analyses'
import { Card } from '../components/Card'
import { ReadFailure } from '../components/ReadFailure'
import { type Column, VirtualTable } from '../components/VirtualTable'
import { ChevronDownIcon } from '../components/icons'
import { readableDetail } from '../format/detail'
import { formatRupees } from '../format/rupees'
import { istDate, istSeconds } from '../format/time'
import { UNKNOWN } from '../format/unknown'
import styles from '../styles/results.module.css'
import { measureText, percentText, significant } from './measureText'
import { columnTitle, inWords, shownColumns, tableTitle } from './tableLabels'

const TIMES = ['ts', 'peak_ts', 'entry_ts', 'exit_ts']
const CHAR_REM = 0.55
const PAD_REM = 1.5
const LEAST_REM = 4
const WIDEST_LINE_REM = 24
const CODE = /^[a-z0-9]+(_[a-z0-9]+)+$/
const MEASURED = ['value', 'low', 'high']
const HALVES = ['first_half_mean', 'second_half_mean']
const SUMMED = ['low', 'high', 'total_net_pnl', 'change', ...HALVES]
const IN_PERCENT = /_pct_of_/

const MONEY_OF: Record<string, readonly string[]> = {
  attribution_days: ['delta', 'gamma', 'theta', 'vega'],
  margin_days: ['span', 'elm', 'premium', 'margin'],
  stability_rolling: ['mean', 'volatility'],
  edge_stability_positions: ['rolling_mean', 'rolling_low', 'rolling_high', 'expanding_mean', 'expanding_low', 'expanding_high'],
  conditioning_target: ['raw', 'targeted'],
  distribution_qq: ['ordered'],
  montecarlo_fan: ['p5', 'p25', 'p50', 'p75', 'p95'],
  charts_mae_mfe: ['credit', 'mae', 'mfe'],
  exits_mtm_path: ['mean_open_pnl', 'low', 'high'],
  options_rank_buckets: ['mean_net_pnl', 'ci_low', 'ci_high'],
  charts_breakdowns: ['net_pnl', 'mean_net_pnl', 'ci_low', 'ci_high', ...HALVES],
  conditional: ['ci_low', 'ci_high'],
  ...Object.fromEntries(
    ['entry_time', 'entry_dte', 'filters', 'described', 'events', 'triggers', 'exits_stop_sweep', 'exits_target_sweep'].map((table) => [
      table,
      SUMMED,
    ]),
  ),
  entry_dte_difference: ['difference', 'low', 'high'],
  cost_sensitivity: ['slippage_paise', 'low', 'high'],
  tail_worst_days: ['max_open_loss', 'margin'],
  walk_forward: ['in_sample_mean_daily_net_pnl', 'out_of_sample_mean_daily_net_pnl'],
}

const SHARE_OF: Record<string, readonly string[]> = {
  exits_stop_sweep: ['level'],
  exits_target_sweep: ['level'],
  cost_sensitivity: ['slippage_pct'],
  dependence_follows: ['low', 'high'],
}

interface Placed {
  at: number
  row: TableRow
}

function numberText(table: string, column: string, value: number, row: TableRow) {
  if (TIMES.includes(column)) {
    return `${istDate(value)} ${istSeconds(value)}`
  }
  const measure = row.metric ?? row.measure
  if (typeof measure === 'string' && MEASURED.includes(column)) {
    return measureText(measure, value)
  }
  if (SHARE_OF[table]?.includes(column)) {
    return percentText(value)
  }
  if (IN_PERCENT.test(column)) {
    return `${significant(value)}%`
  }
  return MONEY_OF[table]?.includes(column) ? formatRupees(value) : measureText(column, value)
}

function wordsText(text: string) {
  if (text.startsWith('{')) {
    return readableDetail(JSON.parse(text))
  }
  return CODE.test(text) ? inWords(text) : text
}

export function cellText(table: string, column: string, row: TableRow) {
  const value: TableValue = row[column] ?? null
  if (value === null) {
    return UNKNOWN
  }
  if (typeof value === 'number') {
    return numberText(table, column, value, row)
  }
  return typeof value === 'string' ? wordsText(value) : value ? 'yes' : 'no'
}

function remOf(header: string, texts: string[]) {
  const longest = texts.reduce((most, text) => Math.max(most, text.length), header.length)
  return Math.max(LEAST_REM, Math.ceil(longest * CHAR_REM + PAD_REM))
}

function textOf(rows: TableRow[], column: string, rem: number) {
  if (!rows.some((row) => typeof row[column] === 'string')) {
    return undefined
  }
  return rem > WIDEST_LINE_REM ? ('wrap' as const) : ('line' as const)
}

export function columnsOf(table: string, rows: TableRow[]): Column<Placed>[] {
  return shownColumns(Object.keys(rows[0] ?? {})).map((column) => {
    const header = columnTitle(column)
    const rem = remOf(
      header,
      rows.map((row) => cellText(table, column, row)),
    )
    return {
      key: column,
      header,
      rem: Math.min(rem, WIDEST_LINE_REM),
      text: textOf(rows, column, rem),
      cell: ({ row }) => cellText(table, column, row),
    }
  })
}

function Rows({ id, name }: { id: string; name: string }) {
  const table = useTable(id, name)
  const read = table.data?.rows
  const rows = useMemo(() => read ?? [], [read])
  const columns = useMemo(() => columnsOf(name, rows), [name, rows])
  return (
    <>
      <ReadFailure what="The table" query={table} />
      {table.isPending && <p className={styles.note}>Reading the table…</p>}
      {table.data && (
        <VirtualTable
          label={tableTitle(name)}
          columns={columns}
          rows={rows.map((row, at) => ({ at, row }))}
          rowKey={({ at }) => at}
          empty="The table holds no row"
        />
      )}
    </>
  )
}

function Table({ id, name }: { id: string; name: string }) {
  const [open, setOpen] = useState(false)
  const body = useId()
  return (
    <div className={styles.reportTable}>
      <button
        type="button"
        data-variant="ghost"
        className={styles.reportTableButton}
        aria-expanded={open}
        aria-controls={body}
        onClick={() => setOpen(!open)}
      >
        {tableTitle(name)}
        <ChevronDownIcon />
      </button>
      <div id={body} hidden={!open}>
        {open && <Rows id={id} name={name} />}
      </div>
    </div>
  )
}

export function AnalysisTables({ id, names }: { id: string; names: string[] }) {
  if (names.length === 0) {
    return null
  }
  return (
    <Card title="Tables" description="The rows behind the numbers and the figures; open one to read it.">
      {names.map((name) => (
        <Table key={name} id={id} name={name} />
      ))}
    </Card>
  )
}
