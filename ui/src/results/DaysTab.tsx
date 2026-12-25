import { useNavigate } from '@tanstack/react-router'
import { type ReactNode, useEffect, useState } from 'react'
import { NO_TRADE_FILTERS, tradesQuery, usePositionPages, useTrades } from '../api/queries/results'
import { useMarketStatus } from '../api/queries/session'
import type { DayRow, DteBasis, GapDay } from '../api/types'
import type { Unknowns } from '../api/types/unknowns'
import { type Column, VirtualTable } from '../components/VirtualTable'
import { dayStatusText, isGap, isLost } from '../format/dayStatus'
import { spanText } from '../format/duration'
import { vixText } from '../format/numbers'
import { istTime } from '../format/time'
import { Card } from '../components/Card'
import { ReadFailure } from '../components/ReadFailure'
import { formatRupees } from '../format/rupees'
import { known } from '../format/unknown'
import styles from '../styles/results.module.css'
import { dteHeader, dteRem } from './dteHeader'
import { gapsByDate } from './GapCrosses'
import { money } from './tradeColumns'
import { DailyChart } from './Charts'
import { UnknownDays, shownOr } from './Unknown'

function viewText(day: DayRow) {
  if (isGap(day)) {
    return isLost(day) ? 'left out' : 'not run'
  }
  return day.kept ? 'kept' : `filtered out${day.removed_by === null ? '' : `: ${day.removed_by}`}`
}

function ofRun(cell: (day: DayRow) => ReactNode) {
  return (day: DayRow) => (isGap(day) ? NOT_RUN : cell(day))
}

function dteText(day: DayRow) {
  return isGap(day) && day.dte_nearest === null ? NOT_RUN : known(day.dte_nearest, String)
}

function gapsText(day: DayRow) {
  return isGap(day) && day.gaps === 0 ? NOT_RUN : day.gaps
}

function clock(ts: number | null) {
  return known(ts, istTime)
}

function vix(value: number | null) {
  return known(value, vixText)
}

const UNDERLYING_FROM_TRADES = 20
const NOT_RUN = '–'

export const dayColumns = (basis?: DteBasis, gaps: Map<string, number> = new Map()): Column<DayRow>[] => [
  { key: 'date', header: 'Date', rem: 7, cell: (day) => day.date },
  { key: 'weekday', header: 'Day', rem: 4, text: 'line', cell: (day) => day.weekday },
  { key: 'dte', header: dteHeader(basis), rem: dteRem(basis), cell: dteText },
  { key: 'status', header: 'Status', rem: 12, text: 'line', cell: dayStatusText },
  { key: 'view', header: 'View', rem: 9, text: 'line', cell: viewText },
  { key: 'trades', header: 'Legs', rem: 5, cell: ofRun((day) => day.trades) },
  { key: 'net', header: 'Net', rem: 9, cell: ofRun((day) => shownOr(day.net_pnl_paise, formatRupees, day.unknown, 'net')) },
  { key: 'gross', header: 'Gross', rem: 9, cell: ofRun((day) => shownOr(day.gross_pnl_paise, formatRupees, day.unknown, 'gross')) },
  { key: 'charges', header: 'Charges', rem: 8.5, cell: ofRun((day) => shownOr(day.charges_paise, formatRupees, day.unknown, 'charges')) },
  { key: 'profit', header: 'Max open profit', rem: 9, cell: ofRun((day) => money(day.max_open_profit_paise)) },
  { key: 'profit_at', header: 'Max profit at', rem: 6.5, cell: ofRun((day) => clock(day.max_profit_ts)) },
  { key: 'loss', header: 'Max open loss', rem: 9, cell: ofRun((day) => money(day.max_open_loss_paise)) },
  { key: 'loss_at', header: 'Max loss at', rem: 6, cell: ofRun((day) => clock(day.max_loss_ts)) },
  { key: 'vix_open', header: 'VIX open', rem: 5.5, cell: ofRun((day) => vix(day.vix_open_x100)) },
  { key: 'vix_entry', header: 'VIX entry', rem: 5.5, cell: ofRun((day) => vix(day.vix_entry_x100)) },
  { key: 'gaps', header: 'Gaps', rem: 4.5, cell: gapsText },
  ...(gaps.size === 0 ? [] : [crossedColumn(gaps)]),
]

function crossedColumn(gaps: Map<string, number>): Column<DayRow> {
  const crossed = (day: DayRow) => {
    const gap = gaps.get(day.date)
    return gap === undefined ? '' : spanText(gap)
  }
  return { key: 'crossed', header: 'Crossed after a gap', rem: 11, cell: crossed }
}

export const DAY_COLUMNS = dayColumns()

function useUnderlying(run: string, view: string) {
  const listed = usePositionPages(run, view, NO_TRADE_FILTERS, false)
  const lacking = listed.data === undefined && !listed.isFetching
  const few = useTrades(run, tradesQuery(view, NO_TRADE_FILTERS, null, UNDERLYING_FROM_TRADES), lacking)
  const found = listed.data?.pages.at(0) ?? few.data
  return { few, read: found !== undefined, underlying: found?.items.at(0)?.underlying }
}

export function DaysTab({
  run,
  view,
  days,
  dteBasis,
  gaps,
  unknown,
}: {
  run: string
  view: string
  days: DayRow[] | undefined
  dteBasis?: DteBasis
  gaps?: GapDay[] | null
  unknown?: Unknowns
}) {
  const navigate = useNavigate()
  const market = useMarketStatus(true)
  const { few, read, underlying } = useUnderlying(run, view)
  const [asked, setAsked] = useState<DayRow | null>(null)
  const held = market.data?.work_held === true
  useEffect(() => {
    if (asked !== null && read) {
      const attached = held ? undefined : run
      const source = attached && asked.data_source === 'candles' ? 'candles' : undefined
      void navigate({ to: '/replay', search: { date: asked.date, underlying, run: attached, source } })
    }
  }, [asked, read, underlying, held, run, navigate])
  return (
    <section aria-label="Days" className={styles.section}>
      {days && (
        <Card title="Daily P&L" description="Each day's net profit; a day the filters removed is greyed.">
          <DailyChart days={days} caption={false} />
          <UnknownDays days={days} unknown={unknown} />
        </Card>
      )}
      <p className={styles.note}>
        {held
          ? 'While the session is open a day opens without the strategy.'
          : 'A click opens the day in the replay, with the strategy attached.'}
      </p>
      <ReadFailure what="The underlying" query={few} />
      <VirtualTable
        label="Days"
        columns={dayColumns(dteBasis, gapsByDate(gaps))}
        rows={days ?? []}
        rowKey={(day) => day.date}
        onRow={setAsked}
        empty={days ? 'No days in this view' : 'Reading the days…'}
      />
    </section>
  )
}
