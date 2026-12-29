import type { AddedLine } from '../../api/types/whatif'
import { ReadFailure, failedFirst } from '../../components/ReadFailure'
import { istTime } from '../../format/time'
import styles from '../../styles/whatIfLines.module.css'
import type { WhatIfPartProps } from '../part'
import { pivotNote, pivotsNamed } from '../pivots'
import { AddLine } from './AddLine'
import { closestNote } from './closestWords'
import { ClosestPaths } from './ClosestPaths'
import { ChartSwitches, type SwitchNotes } from './ChartSwitches'
import { LineTable, lineColumns } from './LineTable'
import { LineWords } from './LineWords'
import { ShareMoves } from './ShareMoves'
import { realSpan, realWords, useRealDay } from './useRealDay'
import { ONE_PAST_DAY } from './words'

const NO_TRACE_YET = 'None yet: it begins 60 minutes after the start.'
const DRAWN_BY_ITSELF = 'Live: the paths are drawn anew once a minute, by themselves.'
const ENDED = 'The market has closed: nothing new is drawn on this picture.'
const NOT_YET = 'The rest of today has not happened yet.'
const LARGEST_HOUR = 'Largest hour: the furthest a line goes within 60 minutes.'

function newSeed() {
  return crypto.getRandomValues(new Uint32Array(1))[0]
}

function minuteOf({ live, picture, setting }: WhatIfPartProps) {
  return live?.minute_ts ?? picture?.minute_ts ?? setting.minute_ts
}

function indexAt(picture: WhatIfPartProps['picture']) {
  return picture?.charts.find(({ of }) => of === 'spot')?.middle[0] ?? null
}

function notesFor({ picture, offer: { marks }, session: { live } }: WhatIfPartProps): SwitchNotes {
  return {
    realDay: live?.snapshot === false ? NOT_YET : null,
    trace: picture !== null && picture.ago.from_ts === null ? NO_TRACE_YET : null,
    closest: closestNote(picture),
    pivots: [pivotNote(picture, marks.paths === true), ...pivotsNamed(picture, marks.paths === true)].filter((note) => note !== null),
  }
}

function Figures({ session, setting, picture, position, switches }: WhatIfPartProps) {
  const { closes_ts: closes, start_ts: start, strikes } = setting
  const spotChart = picture?.charts.find(({ of }) => of === 'spot')
  const strike = spotChart?.held_strike_paise ?? strikes.at_the_money_paise
  const minute = picture?.minute_ts ?? setting.minute_ts
  const span = realSpan({ isWhole: switches.realDay, start, minute, position, closes })
  const { spot, straddle, figures } = useRealDay(session, strike, span)
  const tables = spotChart?.tables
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
  const { session, offer, setting, picture, switches, asking, refused, onAsk, onSwitches } = props
  const isEnded = session.live?.snapshot === true
  const { seed, line, day, closes_ts: closes } = setting
  const askFor = (next: AddedLine | null) => onAsk({ seed, line: next })
  return (
    <div className={styles.part}>
      <LineWords setting={setting} offer={offer} paths={picture?.paths ?? null} asking={asking || isEnded} onRemove={() => askFor(null)} />
      <p className={styles.note}>{ONE_PAST_DAY}</p>
      {isEnded ? (
        <p className={styles.note}>{ENDED}</p>
      ) : (
        <AddLine
          span={{ day, after_ts: minuteOf(props), closes_ts: closes, index_paise: indexAt(picture) }}
          named={offer.named_days}
          isAdded={line !== null}
          asking={asking}
          refused={refused}
          onLine={askFor}
        />
      )}
      <ShareMoves {...props} />
      <div className={styles.seed}>
        {session.live === undefined ? (
          <button
            type="button"
            aria-disabled={asking}
            title="Other paths, from the same past days"
            onClick={asking ? undefined : () => onAsk({ seed: newSeed(), line })}
          >
            Draw again
          </button>
        ) : (
          !isEnded && <p>{DRAWN_BY_ITSELF}</p>
        )}
      </div>
      <Figures {...props} />
      <ClosestPaths {...props} />
      <ChartSwitches switches={switches} notes={notesFor(props)} onSwitches={onSwitches} />
    </div>
  )
}
