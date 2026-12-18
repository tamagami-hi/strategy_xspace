import type { ReactNode } from 'react'
import { EXPIRY_DAY, EXPIRY_SAYS, ExpiryMark } from '../../components/ExpiryMark'
import styles from '../../styles/calendar.module.css'
import { MINUTES_GLYPH, SECONDS_GLYPH, UNTRUSTED_GLYPH } from './calendarDays'

interface LegendEntry {
  name: string
  says: string
  swatch: string | undefined
  mark?: string
  glyph?: { text: string; className: string | undefined }
  drawn?: ReactNode
}

const ENTRIES: LegendEntry[] = [
  {
    name: 'Data',
    says: 'the day is held as seconds with a trusted strike axis, or as minutes; choose the day to replay it',
    swatch: styles.data,
  },
  {
    name: 'Seconds',
    says: "the archive holds the day's per-second file",
    swatch: styles.plain,
    glyph: { text: SECONDS_GLYPH, className: styles.seconds },
  },
  {
    name: 'Minutes',
    says: "FYERS's stored 1-minute candles hold the day; the replay opens it as minutes",
    swatch: styles.plain,
    glyph: { text: MINUTES_GLYPH, className: styles.minutes },
  },
  {
    name: 'Axis untrusted',
    says: 'a schema-1 day whose strikes may be wrong, so runs leave it out unless asked and the replay does not open its seconds',
    swatch: styles.untrusted,
    glyph: { text: UNTRUSTED_GLYPH, className: styles.flag },
  },
  {
    name: 'In the replay store',
    says: 'replays and runs read it from the store, faster than from the archive',
    swatch: styles.plain,
    mark: styles.stored,
  },
  { name: EXPIRY_DAY, says: EXPIRY_SAYS, swatch: `${styles.plain} ${styles.expiryDay}`, drawn: <ExpiryMark className={styles.expiry} /> },
  {
    name: 'No file (a holiday or not saved)',
    says: 'a weekday within the range held that neither the archive nor the minute candles hold',
    swatch: styles.none,
  },
]

export function CalendarLegend() {
  return (
    <ul className={styles.legend} aria-label="Legend">
      {ENTRIES.map(({ name, says, swatch, mark, glyph, drawn }) => (
        <li key={name}>
          <span className={`${styles.swatch} ${swatch}`} aria-hidden="true">
            {mark && <span className={mark} />}
            {glyph && <span className={glyph.className}>{glyph.text}</span>}
            {drawn}
          </span>
          <span>
            <strong>{name}</strong>: {says}
          </span>
        </li>
      ))}
    </ul>
  )
}
