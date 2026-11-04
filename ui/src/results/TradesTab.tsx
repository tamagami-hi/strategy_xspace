import { useState } from 'react'
import { NO_TRADE_FILTERS, type TradeFilters, useTradePages } from '../api/queries/results'
import type { DayRow, TradeRow, TradesPage } from '../api/types'
import { VirtualTable } from '../components/VirtualTable'
import { Problems } from '../pages/admin/Problems'
import styles from '../styles/results.module.css'
import { Tile, valueText } from './Tiles'
import { TradeFilterBar } from './TradeFilterBar'
import { tradeColumns } from './tradeColumns'
import { type KeptDays, dayFilters } from './tradeFilters'

function plural(count: number, word: string) {
  return `${count} ${word}${count === 1 ? '' : 's'}`
}

function FilteredTiles({ metrics }: { metrics: TradesPage['metrics'] }) {
  const { trades, win_rate: winRate, avg_win: avgWin, avg_loss: avgLoss } = metrics
  return (
    <div className={styles.tiles} aria-label="Metrics of the filtered trades">
      <Tile label="Trades" value={valueText(trades)} sample={`${trades.n} trades`} />
      <Tile label="Win rate" value={valueText(winRate)} sample={`${winRate.n} trades`} />
      <Tile label="Average win" value={valueText(avgWin)} sample={`${avgWin.n} wins`} />
      <Tile label="Average loss" value={valueText(avgLoss)} sample={`${avgLoss.n} losses`} />
    </div>
  )
}

function Keep({
  filters,
  days,
  onKeep,
}: {
  filters: TradeFilters
  days: DayRow[]
  onKeep: (kept: KeptDays) => void
}) {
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
}: {
  run: string
  view: string
  from: string
  to: string
  days: DayRow[]
  onKeep: ((kept: KeptDays) => void) | null
}) {
  const [filters, setFilters] = useState<TradeFilters>(NO_TRADE_FILTERS)
  const pages = useTradePages(run, view, filters)
  const fetched = pages.data?.pages ?? []
  const rows: TradeRow[] = fetched.flatMap((page) => page.items)
  const first = fetched.at(0)
  const total = first?.total ?? rows.length
  const filtered = JSON.stringify(filters) !== JSON.stringify(NO_TRADE_FILTERS)
  return (
    <section aria-label="Trades" className={styles.trades}>
      <h3>Trades</h3>
      <TradeFilterBar
        filters={filters}
        from={from}
        to={to}
        onChange={(patch) => setFilters((current) => ({ ...current, ...patch }))}
      />
      {onKeep && <Keep filters={filters} days={days} onKeep={onKeep} />}
      <Problems error={pages.error} />
      {first && (
        <>
          <p className={styles.sample}>
            {filtered ? `The filter keeps ${plural(total, 'trade')}` : `All ${plural(total, 'trade')} of this view`}
          </p>
          <FilteredTiles metrics={first.metrics} />
        </>
      )}
      <VirtualTable
        label="Trades"
        columns={tradeColumns(run)}
        rows={rows}
        rowKey={(trade) => trade.trade_id}
        empty={pages.isPending ? 'Reading the trades…' : 'No trades match'}
      />
      <div className={styles.paging}>
        <span className={styles.note}>
          Showing {rows.length} of {plural(total, 'trade')}
        </span>
        {pages.hasNextPage && (
          <button type="button" disabled={pages.isFetchingNextPage} onClick={() => void pages.fetchNextPage()}>
            More trades
          </button>
        )}
      </div>
    </section>
  )
}
