import { useNavigate } from '@tanstack/react-router'
import { useEffect, useState } from 'react'
import { NO_TRADE_FILTERS, tradesQuery, useTrades } from '../api/queries/results'
import { useMarketStatus } from '../api/queries/session'
import type { DayRow } from '../api/types'
import { type Column, VirtualTable } from '../components/VirtualTable'
import { isGap, statusText } from '../format/dayStatus'
import { vixText } from '../format/numbers'
import { istTime } from '../format/time'
import { ReadFailure } from '../components/ReadFailure'
import { formatRupees } from '../format/rupees'
import { UNKNOWN, known } from '../format/unknown'
import styles from '../styles/results.module.css'
import { money } from './tradeColumns'
import { shownOr } from './Unknown'

function viewText(day: DayRow) {
  if (isGap(day)) {
    return ''
  }
  return day.kept ? 'kept' : `filtered out${day.removed_by === null ? '' : `: ${day.removed_by}`}`
}

function ran(day: DayRow, paise: number | null) {
  return isGap(day) ? UNKNOWN : money(paise)
}

function gapsText(day: DayRow) {
  return isGap(day) && day.gaps === 0 ? UNKNOWN : day.gaps
}

function clock(ts: number | null) {
  return known(ts, istTime)
}

function vix(value: number | null) {
  return known(value, vixText)
}

const UNDERLYING_FROM_TRADES = 20

const COLUMNS: Column<DayRow>[] = [
  { key: 'date', header: 'Date', cell: (day) => day.date },
  { key: 'weekday', header: 'Day', cell: (day) => day.weekday },
  { key: 'dte', header: 'DTE', cell: (day) => known(day.dte_nearest, String) },
  { key: 'status', header: 'Status', cell: (day) => statusText(day.status) },
  { key: 'view', header: 'View', cell: viewText },
  { key: 'trades', header: 'Trades', cell: (day) => day.trades },
  { key: 'net', header: 'Net', cell: (day) => shownOr(day.net_pnl_paise, formatRupees, day.unknown, 'net') },
  { key: 'gross', header: 'Gross', cell: (day) => shownOr(day.gross_pnl_paise, formatRupees, day.unknown, 'gross') },
  { key: 'charges', header: 'Charges', cell: (day) => shownOr(day.charges_paise, formatRupees, day.unknown, 'charges') },
  { key: 'profit', header: 'Max open profit', cell: (day) => ran(day, day.max_open_profit_paise) },
  { key: 'profit_at', header: 'Max profit at', cell: (day) => clock(day.max_profit_ts) },
  { key: 'loss', header: 'Max open loss', cell: (day) => ran(day, day.max_open_loss_paise) },
  { key: 'loss_at', header: 'Max loss at', cell: (day) => clock(day.max_loss_ts) },
  { key: 'vix_open', header: 'VIX open', cell: (day) => vix(day.vix_open_x100) },
  { key: 'vix_entry', header: 'VIX entry', cell: (day) => vix(day.vix_entry_x100) },
  { key: 'gaps', header: 'Gaps', cell: gapsText },
]

export function DaysTab({ run, view, days }: { run: string; view: string; days: DayRow[] | undefined }) {
  const navigate = useNavigate()
  const market = useMarketStatus(true)
  const trades = useTrades(run, tradesQuery(view, NO_TRADE_FILTERS, null, UNDERLYING_FROM_TRADES), true)
  const [asked, setAsked] = useState<string | null>(null)
  const held = market.data?.work_held === true
  const read = trades.data !== undefined
  const underlying = trades.data?.items.at(0)?.underlying
  useEffect(() => {
    if (asked !== null && read) {
      void navigate({ to: '/replay', search: { date: asked, underlying, run: held ? undefined : run } })
    }
  }, [asked, read, underlying, held, run, navigate])
  return (
    <section aria-label="Days" className={styles.section}>
      <p className={styles.note}>
        {held
          ? 'While the session is open a day opens without the strategy.'
          : 'A click opens the day in the replay, with the strategy attached.'}
      </p>
      <ReadFailure what="The underlying" query={trades} />
      <VirtualTable
        label="Days"
        columns={COLUMNS}
        rows={days ?? []}
        rowKey={(day) => day.date}
        onRow={(day) => setAsked(day.date)}
        empty={days ? 'No days in this view' : 'Reading the days…'}
      />
    </section>
  )
}
