import { useId, useState } from 'react'
import { useRunCandleDays } from '../../api/queries/market'
import type { Range } from '../../api/queries/strategies'
import type { SetupSpec } from '../../api/types/runs'
import { counted } from '../../format/counts'
import { hasNoCandleData } from '../../replay/pickerDays'
import styles from '../../styles/runs.module.css'
import layout from '../../styles/setup.module.css'
import { SourceCalendar } from './DayCalendar'
import { type Backing, daySources, underlyingOf } from './setup'
import { walkedDays } from './walkedDays'

function instrumentText(name: string, instrument: Backing['instruments'][number]) {
  const trusted = instrument.trusted_days === undefined ? '' : `, ${instrument.trusted_days} with a trusted axis`
  return `${name} ${instrument.instrument}: ${counted(instrument.days, 'days')} in the range${trusted}`
}

interface Untrusted {
  includeUntrusted: boolean
  onInclude: (include: boolean) => void
}

export function UntrustedDays({ days, includeUntrusted, onInclude }: Untrusted & { days: readonly string[] }) {
  if (days.length === 0) {
    return null
  }
  return (
    <>
      <p className={styles.note}>Left out, their strike axis may be wrong: {days.join(', ')}</p>
      <label>
        <input type="checkbox" checked={includeUntrusted} onChange={(event) => onInclude(event.target.checked)} />
        Include them
      </label>
    </>
  )
}

export function ArchiveFacts({
  spec,
  range,
  found,
  ...untrusted
}: Untrusted & { spec: SetupSpec; range: Range | null; found: Backing }) {
  const [shown, setShown] = useState(false)
  const calendar = useId()
  return (
    <>
      {found.instruments.map((instrument) => (
        <p key={instrument.instrument} className={styles.note}>
          {instrumentText(underlyingOf(spec).name, instrument)}
        </p>
      ))}
      {range && (
        <>
          <button
            type="button"
            data-variant="ghost"
            className={layout.fold}
            aria-expanded={shown}
            aria-controls={calendar}
            onClick={() => setShown(!shown)}
          >
            Show the calendar
          </button>
          <div id={calendar}>
            {daySources(spec).map((source) => (
              <SourceCalendar key={source} source={source} from={range.from} to={range.to} shown={shown} />
            ))}
          </div>
        </>
      )}
      <UntrustedDays days={found.untrustedDays ?? []} {...untrusted} />
    </>
  )
}

export function CandleFacts({ spec, range, timeframe }: { spec: SetupSpec; range: Range | null; timeframe: string }) {
  const { kind, name } = underlyingOf(spec)
  const read = useRunCandleDays(`${kind}:${name}`, timeframe)
  if (read.error) {
    const why = hasNoCandleData(read.error) ? 'no minute candles are held' : 'the minute candles’ days could not be read'
    return <p className={styles.note}>{`${name}: ${why}`}</p>
  }
  if (range === null || read.data === undefined) {
    return null
  }
  const held = walkedDays(read.data, spec, range)
  return <p className={styles.note}>{`${name}: ${held === 0 ? 'no day' : counted(held, 'days')} of minute candles in this range`}</p>
}
