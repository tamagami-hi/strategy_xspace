import { useState } from 'react'
import { NO_TRADE_FILTERS, type TradeFilters, useTradePages } from '../api/queries/results'
import type { DayRow, TradeRow, TradesPage } from '../api/types'
import { Chip } from '../components/Card'
import { ReadFailure } from '../components/ReadFailure'
import { VirtualTable } from '../components/VirtualTable'
import { FilterIcon } from '../components/icons'
import { cellParts, partsText } from '../format/causes'
import { counted, partOf } from '../format/counts'
import { tradeUnit } from '../format/positions'
import { problemsOf } from '../pages/admin/Problems'
import { useKept } from '../pages/shell/kept'
import styles from '../styles/results.module.css'
import tileStyles from '../styles/tiles.module.css'
import { Tile, valueText } from './Tiles'
import { TradeFilterBar } from './TradeFilterBar'
import { tipOf } from './tips'
import { dteHeader } from './dteHeader'
import { PINNED, isCandleTrade, tradeColumns } from './tradeColumns'
import { type KeptDays, dayFilters, tradesPlace } from './tradeFilters'

type Field = keyof TradeFilters

const NAMES: Record<Field, string> = {
  dte: 'DTE',
  moreDte: 'Other DTE',
  weekdays: 'Weekday',
  month: 'Month',
  leg: 'Leg',
  exitReason: 'Exit reason',
  result: 'Win or loss',
  from: 'From',
  to: 'To',
}

const LEFT_OUT_COLUMNS = ['entry', 'leg', 'side', 'reason', 'exit', 'instrument', 'quantity', 'entry_price', 'exit_price', 'gross']

function setChips(filters: TradeFilters) {
  return (Object.keys(NAMES) as Field[]).flatMap((field) => {
    const value = filters[field]
    const shown = Array.isArray(value) ? value.join(', ') : value
    return shown === '' ? [] : [[field, `${NAMES[field]} ${shown}`] as const]
  })
}

function ColumnPicker({
  names,
  hidden,
  onChange,
}: {
  names: [string, string][]
  hidden: string[]
  onChange: (hidden: string[]) => void
}) {
  return (
    <fieldset className={styles.columnPicker}>
      <legend>Columns shown</legend>
      {names.map(([key, header]) => (
        <label key={key}>
          <input
            type="checkbox"
            checked={!hidden.includes(key)}
            onChange={(event) =>
              onChange(event.target.checked ? hidden.filter((each) => each !== key) : [...hidden, key])
            }
          />
          {header}
        </label>
      ))}
    </fieldset>
  )
}

function FilteredTiles({ metrics, unknown }: { metrics: TradesPage['metrics']; unknown: TradesPage['unknown'] }) {
  const { trades, win_rate: winRate, avg_win: avgWin, avg_loss: avgLoss } = metrics
  const unit = tradeUnit(metrics)
  const legs = unit === 'positions' ? (metrics.legs ?? null) : trades.n
  const named = cellParts(unknown?.parts ?? [], 'net')
  const lacking =
    unknown && unknown.trades > 0 && named.length > 0
      ? `${partsText(named)} unknown on ${legs === null ? counted(unknown.trades, 'legs') : partOf(unknown.trades, legs, 'legs')}`
      : null
  const cause = (shown: boolean) => (shown ? [lacking] : [])
  const wins = winRate.value === null ? null : avgWin.n
  const losses = winRate.value === null ? null : avgLoss.n
  return (
    <div className={tileStyles.tiles} aria-label="Metrics of the filtered trades">
      <Tile
        label="Trades"
        value={counted(trades.value, unit)}
        sample={unit === 'positions' ? counted(legs, 'legs') : 'counted by leg'}
        tip={tipOf('trades', [], unit)}
      />
      <Tile
        label="Win rate"
        value={valueText(winRate)}
        sample={counted(winRate.n, unit)}
        more={cause(winRate.value === null)}
        tip={tipOf('win_rate', [], unit)}
      />
      <Tile
        label="Average win"
        value={valueText(avgWin)}
        sample={counted(wins, 'wins')}
        more={cause(wins === null)}
      />
      <Tile
        label="Average loss"
        value={valueText(avgLoss)}
        sample={counted(losses, 'losses')}
        more={cause(losses === null)}
      />
    </div>
  )
}

function Keep({ filters, days, onKeep }: { filters: TradeFilters; days: DayRow[]; onKeep: (kept: KeptDays) => void }) {
  const [told, setTold] = useState(false)
  const kept = dayFilters(filters, days)
  return (
    <div className={styles.paging}>
      <button
        type="button"
        disabled={kept === null}
        onClick={() => {
          if (kept !== null) {
            onKeep(kept)
            setTold(true)
          }
        }}
      >
        Keep as adjustment
      </button>
      <span className={styles.note}>
        {told
          ? 'The day filters are in the adjustments panel: Apply records them as one more trial.'
          : 'Leg, exit reason and win or loss stay a view: they are not day filters.'}
      </span>
    </div>
  )
}

export function TradesTab({
  run,
  view,
  from,
  to,
  days,
  onKeep,
  trial,
}: {
  run: string
  view: string
  from: string
  to: string
  days: DayRow[]
  onKeep: ((kept: KeptDays) => void) | null
  trial: boolean
}) {
  const place = tradesPlace(run, view)
  const [filters, setFilters] = useKept<TradeFilters>(`${place}:filters`, NO_TRADE_FILTERS)
  const [open, setOpen] = useKept<'filter' | 'columns' | null>(`${place}:open`, null)
  const [hidden, setHidden] = useKept<string[]>(`${place}:columns`, [])
  const chips = setChips(filters)
  const pages = useTradePages(run, view, filters)
  const fetched = pages.data?.pages ?? []
  const rows: TradeRow[] = fetched.flatMap((page) => page.items)
  const first = fetched.at(0)
  const columns = tradeColumns(run, rows.some(isCandleTrade), first?.dte_basis, trial)
  const total = first?.total ?? rows.length
  const leftOut = first?.left_out ?? []
  const filtered = JSON.stringify(filters) !== JSON.stringify(NO_TRADE_FILTERS)
  return (
    <section aria-label="Trades" className={styles.section}>
      <div className={styles.toolbar}>
        <button
          type="button"
          aria-expanded={open === 'filter'}
          aria-controls="trade-filters"
          onClick={() => setOpen(open === 'filter' ? null : 'filter')}
        >
          <FilterIcon />
          Filter
        </button>
        {chips.length > 0 && (
          <div role="group" aria-label="Filters set" className={styles.chips}>
            {chips.map(([field, label]) => (
              <Chip
                key={field}
                label={label}
                onRemove={() => setFilters((current) => ({ ...current, [field]: NO_TRADE_FILTERS[field] }))}
              />
            ))}
          </div>
        )}
        <button
          type="button"
          className={styles.pushRight}
          aria-expanded={open === 'columns'}
          onClick={() => setOpen(open === 'columns' ? null : 'columns')}
        >
          Columns
        </button>
      </div>
      {open === 'filter' && (
        <div id="trade-filters" className={styles.filterPanel}>
          <TradeFilterBar
            dteLabel={dteHeader(first?.dte_basis)}
            filters={filters}
            from={from}
            to={to}
            onChange={(patch) => setFilters((current) => ({ ...current, ...patch }))}
          />
        </div>
      )}
      {open === 'columns' && (
        <ColumnPicker
          names={columns.filter((column) => !PINNED.includes(column.key)).map((column) => [column.key, column.header])}
          hidden={hidden}
          onChange={setHidden}
        />
      )}
      {onKeep && <Keep filters={filters} days={days} onKeep={onKeep} />}
      <ReadFailure what="The trades" query={pages} alone={problemsOf} />
      {first && (
        <>
          <p className={styles.note}>
            {filtered ? `The filter keeps ${counted(total, 'trades')}` : `All ${counted(total, 'trades')} of this view`}
          </p>
          <FilteredTiles metrics={first.metrics} unknown={first.unknown} />
        </>
      )}
      <VirtualTable
        label="Trades"
        columns={columns.filter((column) => !hidden.includes(column.key))}
        rows={rows}
        rowKey={(trade) => trade.trade_id}
        empty={pages.isPending ? 'Reading the trades…' : 'No trades match'}
      />
      <div className={styles.paging}>
        <span className={styles.note}>Showing {partOf(rows.length, total, 'trades')}</span>
        {pages.hasNextPage && (
          <button type="button" disabled={pages.isFetchingNextPage} onClick={() => void pages.fetchNextPage()}>
            More trades
          </button>
        )}
      </div>
      {leftOut.length > 0 && (
        <>
          <p className={styles.note}>
            {counted(leftOut.length, 'legs')} left out of every figure: an exit of the position had no price, or a split came while it was held
          </p>
          <VirtualTable
            label="Trades left out"
            columns={columns.filter((column) => LEFT_OUT_COLUMNS.includes(column.key))}
            rows={leftOut}
            rowKey={(trade) => trade.trade_id}
            empty="No trade is left out"
          />
        </>
      )}
    </section>
  )
}
