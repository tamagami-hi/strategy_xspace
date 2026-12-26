import type { AddedLine, PictureAnswer, WhatIfOffer } from '../../api/types/whatif'
import { ReadFailure, failedFirst } from '../../components/ReadFailure'
import { istTime } from '../../format/time'
import styles from '../../styles/whatIfLines.module.css'
import type { WhatIfPartProps } from '../part'
import { pivotNote } from '../pivots'
import { AddLine } from './AddLine'
import { closestNote } from './closestWords'
import { ClosestPaths } from './ClosestPaths'
import { ChartSwitches, type SwitchNotes } from './ChartSwitches'
import { LineTable, lineColumns } from './LineTable'
import { LineWords } from './LineWords'
import { realSpan, realWords, useRealDay } from './useRealDay'

const NO_TRACE_YET = 'None yet: it begins 60 minutes after the start.'
const LARGEST_HOUR = 'Largest hour: the furthest a line goes within 60 minutes.'

function newSeed() {
  return crypto.getRandomValues(new Uint32Array(1))[0]
}

function minuteOf({ live, picture, setting }: WhatIfPartProps) {
  return live?.minute_ts ?? picture?.minute_ts ?? setting.minute_ts
}

function notesFor(picture: PictureAnswer | null, { marks }: WhatIfOffer): SwitchNotes {
  return {
    trace: picture !== null && picture.ago.from_ts === null ? NO_TRACE_YET : null,
    closest: closestNote(picture),
    pivots: pivotNote(picture, marks.paths === true),
  }
}

function Figures({ session, setting, picture, position, switches }: WhatIfPartProps) {
  const { closes_ts: closes, start_ts: start, strikes } = setting
  const strike = strikes.at_the_money_paise
  const minute = picture?.minute_ts ?? setting.minute_ts
  const span = realSpan({ isWhole: switches.realDay, start, minute, position, closes })
  const { spot, straddle, figures } = useRealDay(session, strike, span)
  const tables = picture?.charts.find(({ of }) => of === 'spot')?.tables
  if (tables === undefined) {
    return <p className={styles.note}>The figures of the lines come with the picture.</p>
  }
  const isRealShown = span !== null && !failedFirst(spot)
  const real = isRealShown ? [{ key: 'real' as const, name: 'Real', figures, until: span.isWhole ? null : span.to }] : []
  return (
    <LineTable columns={[...lineColumns(tables), ...real]} strike={strike}>
      <div className={styles.note}>
        <p>{`Each line from ${istTime(minute)} to the close at ${istTime(closes)}, by the minutes' closes.`}</p>
        <p>{realWords(span)}</p>
        <p>{LARGEST_HOUR}</p>
      </div>
      <ReadFailure what="The real day" query={spot} />
      <ReadFailure what="The real day's straddle" query={straddle} />
    </LineTable>
  )
}

export function LinesPart(props: WhatIfPartProps) {
  const { offer, setting, picture, switches, asking, refused, onAsk, onSwitches } = props
  const { seed, line, day, closes_ts: closes } = setting
  const askFor = (next: AddedLine | null) => onAsk({ seed, line: next })
  return (
    <div className={styles.part}>
      <LineWords setting={setting} offer={offer} paths={picture?.paths ?? null} asking={asking} onRemove={() => askFor(null)} />
      <AddLine
        span={{ day, after_ts: minuteOf(props), closes_ts: closes }}
        named={offer.named_days}
        isAdded={line !== null}
        asking={asking}
        refused={refused}
        onLine={askFor}
      />
      <div className={styles.seed}>
        <p>{`Drawn with the seed ${seed}.`}</p>
        <button
          type="button"
          aria-disabled={asking}
          title="Other paths, from the same past days"
          onClick={asking ? undefined : () => onAsk({ seed: newSeed(), line })}
        >
          Draw again
        </button>
      </div>
      <Figures {...props} />
      <ClosestPaths {...props} />
      <ChartSwitches switches={switches} notes={notesFor(picture, offer)} onSwitches={onSwitches} />
    </div>
  )
}
