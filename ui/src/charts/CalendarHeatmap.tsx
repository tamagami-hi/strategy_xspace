import { useMemo } from 'react'
import type { DayRow } from '../api/types'
import { dayStatusText, isGap } from '../format/dayStatus'
import { formatRupees } from '../format/rupees'
import { UNKNOWN } from '../format/unknown'
import { type ChartTheme, useChartTheme } from './chartTheme'
import { compactMargin, plotlyScale, rootFontPixels } from './figures'
import { type Figure, PlotlyFigure } from './PlotlyFigure'

const DAY_MS = 86_400_000
const WEEK = ['mon', 'tue', 'wed', 'thu', 'fri', 'sat', 'sun']
const WORK_DAYS = 5
const CELL_GAP_REM = 0.125
const MOST_WEEK_LABELS = 6
const MONTHS = ['Jan', 'Feb', 'Mar', 'Apr', 'May', 'Jun', 'Jul', 'Aug', 'Sep', 'Oct', 'Nov', 'Dec']

type CalendarDay = Pick<DayRow, 'date' | 'status' | 'net_pnl_paise' | 'removed_by'> &
  Partial<Pick<DayRow, 'first_entry_ts' | 'data_source'>>

function place(date: string) {
  const at = Date.parse(`${date}T00:00:00Z`)
  const weekday = (new Date(at).getUTCDay() + WEEK.length - 1) % WEEK.length
  return { weekday, monday: new Date(at - weekday * DAY_MS).toISOString().slice(0, 10) }
}

function hover(day: CalendarDay) {
  if (day.net_pnl_paise === null) {
    return `${day.date}: ${isGap(day) ? dayStatusText(day) : UNKNOWN}`
  }
  const removed = day.removed_by === null ? '' : `, removed by ${day.removed_by}`
  return `${day.date}: ${formatRupees(day.net_pnl_paise)}${removed}`
}

function shortDate(date: string) {
  const [, month, day] = date.split('-').map(Number)
  return `${day} ${MONTHS[month - 1]}`
}

function weekAxis(weeks: string[]) {
  const step = Math.max(1, Math.ceil(weeks.length / MOST_WEEK_LABELS))
  const tickvals = weeks.filter((_, at) => at % step === 0)
  const years = [...new Set([weeks.at(0), weeks.at(-1)].map((week) => week?.slice(0, 4)))]
  return {
    type: 'category',
    tickmode: 'array',
    tickvals,
    ticktext: tickvals.map(shortDate),
    tickangle: 0,
    title: { text: `Week of, ${years.join(' to ')}` },
  }
}

export function calendarFigure(days: CalendarDay[], theme: ChartTheme): Figure {
  const placed = days.map((day) => ({ day, ...place(day.date) }))
  const weeks = [...new Set(placed.map(({ monday }) => monday))].sort()
  const last = Math.max(WORK_DAYS - 1, ...placed.map(({ weekday }) => weekday))
  const rows = WEEK.slice(0, last + 1)
  const blank = <T,>(value: T) => rows.map(() => weeks.map(() => value))
  const z = blank<number | null>(null)
  const text = blank('')
  placed.forEach(({ day, weekday, monday }) => {
    const column = weeks.indexOf(monday)
    z[weekday][column] = day.net_pnl_paise
    text[weekday][column] = hover(day)
  })
  const colorscale = plotlyScale(theme.diverging)
  const gap = CELL_GAP_REM * rootFontPixels()
  return {
    data: [{ type: 'heatmap', x: weeks, y: rows, z, text, hoverinfo: 'text', zmid: 0, colorscale, showscale: false, xgap: gap, ygap: gap }],
    layout: { margin: compactMargin(), yaxis: { autorange: 'reversed' }, xaxis: weekAxis(weeks) },
  }
}

export function CalendarHeatmap({ days }: { days: CalendarDay[] }) {
  const theme = useChartTheme()
  const figure = useMemo(() => calendarFigure(days, theme), [days, theme])
  return <PlotlyFigure label="Calendar of daily P&L" figure={figure} />
}
