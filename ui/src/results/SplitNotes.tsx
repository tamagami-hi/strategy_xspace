import { useReport } from '../api/queries/analyses'
import type { TableRow } from '../api/types/analyses'
import { counted } from '../format/counts'
import styles from '../styles/results.module.css'
import { type Read, WorkItOut } from './ReadGroup'

const VOLATILITY = 'attribution.vega'
const OUR_OWN = 'own'
const BY_THE_CLOCK = 'market_clock'
const BY_THE_CALENDAR = 'calendar'
const CLOCKED = 'NIFTY'
const OUR_VOLATILITY =
  "On the days of minute candles the volatility is our own, from each minute's close, whatever IV the run itself was given."
const VOLATILITY_BEFORE =
  'This split was made before the volatility of candle days was always our own: on those days it stands on the IV form the run was given.'
const THE_CLOCK =
  'Time is counted by how much NIFTY usually moves in each stretch, so a night weighs less than by the hours; what is left over is volatility.'
const THE_CALENDAR =
  'Time is counted by the calendar, a night like trading hours. With days left to the expiry, part of what time made stands under volatility.'
const TIME_BEFORE =
  'This split was made when time was counted by the calendar alone, a night like trading hours. Made again, it goes by how much NIFTY usually moves.'

export interface TimeTold {
  byTheClock: number
  byTheCalendar: number
}

export interface SplitRead extends Read {
  underlying: string | undefined
}

type Minutes = 'ours' | 'older' | 'none'
type Params = Record<string, unknown> | undefined

function timeIn(params: Params): TimeTold | null {
  const told = params?.time_by
  if (typeof told !== 'object' || told === null) {
    return null
  }
  const days = new Map(Object.entries(told))
  return { byTheClock: Number(days.get(BY_THE_CLOCK) ?? 0), byTheCalendar: Number(days.get(BY_THE_CALENDAR) ?? 0) }
}

export function timeOfRows(every: TableRow[], kept: TableRow[]): TimeTold | null {
  if (every.length > 0 && !every.some((row) => 'time_by' in row)) {
    return null
  }
  const days = (by: string) => kept.filter((row) => row.time_by === by).length
  return { byTheClock: days(BY_THE_CLOCK), byTheCalendar: days(BY_THE_CALENDAR) }
}

function minutesIn(params: Params): Minutes {
  const sources = params?.sources
  if (typeof sources !== 'object' || sources === null || !('minutes' in sources)) {
    return 'none'
  }
  return params?.minutes_iv === OUR_OWN ? 'ours' : 'older'
}

function timeText({ byTheClock, byTheCalendar }: TimeTold): string | null {
  if (byTheClock === 0) {
    return byTheCalendar === 0 ? null : THE_CALENDAR
  }
  const without = `On ${counted(byTheCalendar, 'days')} it goes by the calendar: within an expiry day, and where that is not known.`
  return byTheCalendar === 0 ? THE_CLOCK : `${THE_CLOCK} ${without}`
}

function Notes({ read, minutes, time }: { read: SplitRead; minutes: Minutes; time: TimeTold | null }) {
  const gains = time === null && read.underlying === CLOCKED
  const told = time ?? { byTheClock: 0, byTheCalendar: 1 }
  const said = [minutes === 'ours' ? OUR_VOLATILITY : null, gains ? null : timeText(told)]
  const older = [minutes === 'older' ? VOLATILITY_BEFORE : null, gains ? TIME_BEFORE : null]
  const again = older.filter((text) => text !== null)
  return (
    <>
      {said.map((text) => text && <p key={text} className={styles.note}>{text}</p>)}
      {again.length > 0 && <WorkItOut read={read} text={again.join(' ')} />}
    </>
  )
}

export function SplitNotes({ id, read, time }: { id: string; read: SplitRead; time?: TimeTold | null }) {
  const report = useReport(id).data
  if (report === undefined) {
    return null
  }
  const params = report.items[VOLATILITY]?.params
  return <Notes read={read} minutes={minutesIn(params)} time={time === undefined ? timeIn(params) : time} />
}

export function TimeNote({ read, time }: { read: SplitRead; time: TimeTold | null }) {
  return <Notes read={read} minutes="none" time={time} />
}
