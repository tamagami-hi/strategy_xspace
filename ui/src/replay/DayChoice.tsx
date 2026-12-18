import type { DaySource } from '../api/types/replay'
import { DayOption } from '../components/ExpiryMark'
import styles from '../styles/replay.module.css'
import { byYear, dayText, expiryOf, sourcesOf } from './pickerDays'
import type { DayChoice } from './useDayChoice'

const SOURCE_WORDS: Record<DaySource, string> = {
  seconds: 'Seconds, from the archive',
  candles: 'Minute candles, from FYERS',
}
const NO_CHAIN_FILE = 'No chain file for this day'

export function DaySelect({ choice }: { choice: DayChoice }) {
  const { days, labelled, stock, date, onDate } = choice
  return (
    <label>
      Day
      <select value={date} onChange={(event) => onDate(event.target.value)}>
        <option value="">choose one</option>
        {byYear(days).map(([year, held]) => (
          <optgroup key={year} label={year}>
            {held.map((day) => (
              <DayOption
                key={day.date}
                date={day.date}
                expiry={expiryOf(day)}
                text={dayText(day, labelled, stock)}
                disabled={sourcesOf(day).length === 0}
              />
            ))}
          </optgroup>
        ))}
      </select>
    </label>
  )
}

export function SourceSelect({ choice }: { choice: DayChoice }) {
  const { sources, source, onSource } = choice
  if (sources.length < 2 || source === null) {
    return null
  }
  return (
    <label>
      Data
      <select value={source} onChange={(event) => onSource(event.target.value as DaySource)}>
        {sources.map((each) => (
          <option key={each} value={each}>
            {SOURCE_WORDS[each]}
          </option>
        ))}
      </select>
    </label>
  )
}

export function NoChainNote({ choice }: { choice: DayChoice }) {
  const { day, source, stock } = choice
  const candles = day?.candles
  if (stock || source !== 'candles' || candles?.chain !== false) {
    return null
  }
  const opens = candles.vix === true ? 'it opens with the spot and India VIX' : 'it opens with the spot, and India VIX has no file that day'
  return <p className={styles.note}>{`${NO_CHAIN_FILE}: ${opens}.`}</p>
}

export function CandleNote({ choice }: { choice: DayChoice }) {
  return choice.candleNote === null ? null : <p className={styles.note}>{choice.candleNote}</p>
}
