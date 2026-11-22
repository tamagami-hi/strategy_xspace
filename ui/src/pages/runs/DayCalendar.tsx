import { useMarketDays } from '../../api/queries/runs'
import type { MarketDay } from '../../api/types/runs'
import { counted } from '../../format/counts'
import styles from '../../styles/runs.module.css'
import { failedFirst } from '../../components/ReadFailure'
import { ReadAgain } from '../../components/ReadAgain'

const WEEKDAYS = ['Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat', 'Sun']
const DAYS_IN_WEEK = 7
const monthName = new Intl.DateTimeFormat('en-GB', { month: 'long', year: 'numeric', timeZone: 'UTC' })

function weeksOf(month: string) {
  const [year, index] = month.split('-').map(Number)
  const first = new Date(Date.UTC(year, index - 1, 1))
  const length = new Date(Date.UTC(year, index, 0)).getUTCDate()
  const padding = (first.getUTCDay() + DAYS_IN_WEEK - 1) % DAYS_IN_WEEK
  const cells = [
    ...Array.from({ length: padding }, () => null),
    ...Array.from({ length }, (_, day) => `${month}-${String(day + 1).padStart(2, '0')}`),
  ]
  return Array.from({ length: Math.ceil(cells.length / DAYS_IN_WEEK) }, (_, week) =>
    cells.slice(week * DAYS_IN_WEEK, (week + 1) * DAYS_IN_WEEK),
  )
}

function cellOf(date: string, day: MarketDay | undefined, inRange: boolean) {
  if (!inRange) {
    return { label: `${date}, outside the range`, className: styles.outside }
  }
  if (day === undefined) {
    return { label: `${date}, not in the archive`, className: undefined }
  }
  return day.axis_trusted
    ? { label: `${date}, in the archive`, className: styles.held }
    : { label: `${date}, in the archive, strike axis untrusted`, className: styles.untrusted }
}

function Month({ month, days, from, to }: { month: string; days: Map<string, MarketDay>; from: string; to: string }) {
  const [year, index] = month.split('-').map(Number)
  const name = monthName.format(Date.UTC(year, index - 1, 1))
  return (
    <table aria-label={name} className={styles.month}>
      <caption>{name}</caption>
      <thead>
        <tr>
          {WEEKDAYS.map((weekday) => (
            <th key={weekday}>{weekday}</th>
          ))}
        </tr>
      </thead>
      <tbody>
        {weeksOf(month).map((week) => (
          <tr key={week.find((date) => date !== null)}>
            {week.map((date, slot) => {
              if (date === null) {
                return <td key={slot} />
              }
              const { label, className } = cellOf(date, days.get(date), date >= from && date <= to)
              return (
                <td key={date} aria-label={label} title={label} className={className}>
                  {Number(date.slice(-2))}
                </td>
              )
            })}
          </tr>
        ))}
      </tbody>
    </table>
  )
}

export function DayCalendar({
  label,
  days,
  from,
  to,
  shown = true,
}: {
  label: string
  days: MarketDay[]
  from: string
  to: string
  shown?: boolean
}) {
  const inRange = days.filter((day) => day.date >= from && day.date <= to)
  const months = [...new Set(inRange.map((day) => day.date.slice(0, 7)))].toSorted()
  const held = new Map(inRange.map((day) => [day.date, day]))
  return (
    <div className={styles.group}>
      <p className={styles.note}>
        {label}: {inRange.length === 0 ? 'no day' : counted(inRange.length, 'days')} in the archive in this range
      </p>
      <div hidden={!shown}>
        <div className={styles.calendar}>
          {months.map((month) => (
            <Month key={month} month={month} days={held} from={from} to={to} />
          ))}
        </div>
      </div>
    </div>
  )
}

function folderOf(source: string) {
  const [kind, name] = source.split(':')
  return { index: `INDICES/${name}`, index_fno: 'INDICES_FnO', stocks: 'STOCKS' }[kind] ?? source
}

export function SourceCalendar({ source, from, to, shown }: { source: string; from: string; to: string; shown: boolean }) {
  const days = useMarketDays(source)
  const folder = folderOf(source)
  if (failedFirst(days)) {
    return <p className={styles.note}>The archive's days could not be read: {folder}</p>
  }
  return days.data ? (
    <>
      <ReadAgain what="The archive's days" query={days} />
      <DayCalendar label={folder} days={days.data.days} from={from} to={to} shown={shown} />
    </>
  ) : null
}
