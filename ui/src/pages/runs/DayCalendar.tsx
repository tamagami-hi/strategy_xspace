import { useMarketDays } from '../../api/queries/market'
import type { MarketDay } from '../../api/types/runs'
import { EXPIRY_WORDS, ExpiryKey, ExpiryMark, isExpiryDay } from '../../components/ExpiryMark'
import { type DayCell, MonthTable } from '../../components/MonthTable'
import { counted } from '../../format/counts'
import styles from '../../styles/runs.module.css'
import { failedFirst } from '../../components/ReadFailure'
import { ReadAgain } from '../../components/ReadAgain'

function heldCell(date: string, day: MarketDay): DayCell {
  const held = day.axis_trusted
    ? { label: `${date}, in the archive`, className: styles.held }
    : { label: `${date}, in the archive, strike axis untrusted`, className: styles.untrusted }
  if (!isExpiryDay(date, day.expiry)) {
    return held
  }
  const content = (
    <>
      {Number(date.slice(-2))}
      <ExpiryMark className={styles.expiry} />
    </>
  )
  return { label: `${held.label}, ${EXPIRY_WORDS}`, className: `${held.className} ${styles.expiryDay}`, content }
}

function cellOf(date: string, day: MarketDay | undefined, inRange: boolean): DayCell {
  if (!inRange) {
    return { label: `${date}, outside the range`, className: styles.outside }
  }
  if (day === undefined) {
    return { label: `${date}, not in the archive`, className: undefined }
  }
  return heldCell(date, day)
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
            <MonthTable
              key={month}
              month={month}
              className={styles.month}
              cellOf={(date) => cellOf(date, held.get(date), date >= from && date <= to)}
            />
          ))}
        </div>
        {inRange.some((day) => isExpiryDay(day.date, day.expiry)) && <ExpiryKey />}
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
