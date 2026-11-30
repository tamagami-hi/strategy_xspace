import styles from '../../styles/calendar.module.css'

interface LegendEntry {
  name: string
  says: string
  swatch: string | undefined
  mark?: string
}

const ENTRIES: LegendEntry[] = [
  {
    name: 'Data',
    says: 'its file is in the archive and its strike axis is trusted; choose the day to replay it',
    swatch: styles.data,
  },
  {
    name: 'Axis untrusted',
    says: 'a schema-1 day whose strikes may be wrong, so runs leave it out unless asked and the replay does not open it',
    swatch: styles.untrusted,
  },
  {
    name: 'In the replay store',
    says: 'replays and runs read it from the store, faster than from the archive',
    swatch: styles.plain,
    mark: styles.stored,
  },
  { name: 'Expiry', says: "an expiry date the archive's option chains name", swatch: styles.plain, mark: styles.expiry },
  { name: 'No data', says: "a weekday within the archive's range with no file", swatch: styles.none },
]

export function CalendarLegend() {
  return (
    <ul className={styles.legend} aria-label="Legend">
      {ENTRIES.map(({ name, says, swatch, mark }) => (
        <li key={name}>
          <span className={`${styles.swatch} ${swatch}`} aria-hidden="true">
            {mark && <span className={mark} />}
          </span>
          <span>
            <strong>{name}</strong>: {says}
          </span>
        </li>
      ))}
    </ul>
  )
}
