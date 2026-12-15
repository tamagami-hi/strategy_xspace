import { holidaysKey, useHolidays, useWeekendSessions, weekendSessionsKey } from '../../api/queries/admin'
import styles from '../../styles/admin.module.css'
import { DayRows, type DayKind } from './DayRows'
const HOLIDAYS: DayKind = {
  path: '/api/v1/admin/holidays',
  queryKey: holidaysKey,
  noun: 'holiday',
  what: 'The holidays',
  title: 'a holiday',
  rows: 'Exchange holidays',
  empty: 'No holiday is entered, so the session holds work on every weekday.',
}
const WEEKEND: DayKind = {
  path: '/api/v1/admin/weekend-sessions',
  queryKey: weekendSessionsKey,
  noun: 'full weekend session',
  what: 'The full weekend sessions',
  title: 'a full weekend session',
  rows: 'Full weekend sessions',
  empty: 'No full weekend session is entered, so no Saturday or Sunday counts as a session.',
  hint: 'A Saturday or Sunday the exchange trades a full session, such as a Budget day. Session DTE counts it; a special session such as Muhurat goes under special sessions instead.',
}
export function AdminHolidaysPage() {
  const holidays = useHolidays()
  const weekend = useWeekendSessions()
  return (
    <section className={styles.page} aria-label="Exchange holidays">
      <DayRows kind={HOLIDAYS} days={holidays} />
      <DayRows kind={WEEKEND} days={weekend} />
    </section>
  )
}
