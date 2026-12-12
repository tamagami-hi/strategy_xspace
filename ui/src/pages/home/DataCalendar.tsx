import { Link } from '@tanstack/react-router'
import { type ReactNode, useMemo, useState } from 'react'
import { useIndexCandleDays, useIndexDays } from '../../api/queries/market'
import { useUnderlyings } from '../../api/queries/strategies'
import { Card } from '../../components/Card'
import { type DayCell, MonthTable } from '../../components/MonthTable'
import { monthOf, shiftMonth } from '../../format/months'
import { candleNoteOf, hasNoCandleData } from '../../replay/pickerDays'
import styles from '../../styles/calendar.module.css'
import { ReadOrRetry, UnderlyingPicker } from './CalendarControls'
import { CalendarLegend } from './CalendarLegend'
import {
  type ArchiveDays,
  type CalendarDay,
  type DayState,
  MINUTES_GLYPH,
  SECONDS_GLYPH,
  UNTRUSTED_GLYPH,
  archiveOf,
  chainNames,
  dayOf,
  dayText,
  opens,
} from './calendarDays'

const TONES: Record<DayState, string | undefined> = {
  data: styles.data,
  untrusted: styles.untrusted,
  none: styles.none,
  weekend: styles.weekend,
  outside: styles.outside,
}

const DESCRIPTION =
  "Which days an underlying is held as seconds in the archive and as minutes in FYERS's candles, and which have a strike axis that may be wrong"

interface Asked {
  underlying: string | null
  month: string | null
}

function DayFace({ day }: { day: CalendarDay }) {
  return (
    <>
      {Number(day.date.slice(-2))}
      {day.state === 'untrusted' && (
        <span className={styles.flag} aria-hidden="true">
          {UNTRUSTED_GLYPH}
        </span>
      )}
      {day.seconds && (
        <span className={styles.seconds} aria-hidden="true">
          {SECONDS_GLYPH}
        </span>
      )}
      {day.minutes && (
        <span className={styles.minutes} aria-hidden="true">
          {MINUTES_GLYPH}
        </span>
      )}
      {day.stored && <span className={styles.stored} aria-hidden="true" />}
      {day.expiry && <span className={styles.expiry} aria-hidden="true" />}
    </>
  )
}

function cellsOf(archive: ArchiveDays, underlying: string) {
  return (date: string): DayCell => {
    const day = dayOf(archive, date)
    const text = dayText(day)
    if (!opens(day)) {
      return { label: text, className: TONES[day.state], content: <DayFace day={day} /> }
    }
    return {
      className: TONES[day.state],
      content: (
        <Link to="/replay" search={{ date, underlying }} aria-label={`${text}. Replay ${underlying} on this day`} title={text}>
          <DayFace day={day} />
        </Link>
      ),
    }
  }
}

function Steps({ month, first, newest, onMonth }: { month: string; first: string; newest: string; onMonth: (month: string) => void }) {
  return (
    <div className={styles.steps}>
      <button type="button" disabled={month <= first} onClick={() => onMonth(shiftMonth(month, -1))}>
        <span aria-hidden="true">‹</span>
        Previous month
      </button>
      <button type="button" disabled={month >= newest} onClick={() => onMonth(shiftMonth(month, 1))}>
        Next month
        <span aria-hidden="true">›</span>
      </button>
    </div>
  )
}

function ShownMonth({
  underlying,
  asked,
  picker,
  onMonth,
}: {
  underlying: string
  asked: string | null
  picker: ReactNode
  onMonth: (month: string) => void
}) {
  const days = useIndexDays(underlying)
  const minutes = useIndexCandleDays(underlying)
  const noMinutes = hasNoCandleData(minutes.error)
  const minutesRead = minutes.data !== undefined || minutes.isError
  const archive = useMemo(() => {
    if (days.data === undefined || !minutesRead) {
      return null
    }
    const held = noMinutes ? [] : (minutes.data?.days ?? [])
    return archiveOf(days.data.days, held.map(({ date }) => date))
  }, [days.data, minutes.data, minutesRead, noMinutes])
  const note = noMinutes ? null : candleNoteOf(minutes.data)
  const reading = !days.isError && (days.data === undefined || !minutesRead)
  const failure = (
    <>
      <ReadOrRetry what={`${underlying}'s days in the archive`} retry="Read the days again" query={days} />
      {!noMinutes && <ReadOrRetry what={`${underlying}'s minute candles`} retry="Read the minutes again" query={minutes} />}
      {note !== null && <p className={styles.note}>{note}</p>}
    </>
  )
  if (archive === null) {
    return (
      <>
        <div className={styles.controls}>{picker}</div>
        {failure}
        {!days.isError && (
          <p className={styles.note}>{reading ? `Reading ${underlying}'s days…` : `${underlying} has no day as seconds or minutes.`}</p>
        )}
      </>
    )
  }
  const first = monthOf(archive.first)
  const newest = monthOf(archive.newest)
  const month = asked !== null && asked >= first && asked <= newest ? asked : newest
  return (
    <>
      <div className={styles.controls}>
        {picker}
        <Steps month={month} first={first} newest={newest} onMonth={onMonth} />
      </div>
      {failure}
      <MonthTable month={month} className={styles.month} cellOf={cellsOf(archive, underlying)} />
    </>
  )
}

export function DataCalendar() {
  const catalogue = useUnderlyings()
  const names = chainNames(catalogue.data)
  const [asked, setAsked] = useState<Asked>({ underlying: null, month: null })
  const underlying = asked.underlying !== null && names.includes(asked.underlying) ? asked.underlying : (names[0] ?? null)
  const picker = (
    <UnderlyingPicker
      names={names}
      value={underlying}
      placeholder={catalogue.data ? 'none' : 'Reading…'}
      onChange={(name) => setAsked({ underlying: name, month: null })}
    />
  )
  return (
    <Card title="Data calendar" description={DESCRIPTION}>
      <div className={styles.body}>
        <div className={styles.shown}>
          {underlying === null ? (
            <>
              <div className={styles.controls}>{picker}</div>
              <ReadOrRetry what="The archive's catalogue" retry="Read the catalogue again" query={catalogue} />
              {catalogue.data && <p className={styles.note}>The archive holds no index option chain yet.</p>}
            </>
          ) : (
            <ShownMonth
              underlying={underlying}
              asked={asked.month}
              picker={picker}
              onMonth={(month) => setAsked({ underlying, month })}
            />
          )}
        </div>
        <CalendarLegend />
      </div>
    </Card>
  )
}
