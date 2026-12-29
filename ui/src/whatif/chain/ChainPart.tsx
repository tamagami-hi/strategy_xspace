import type { ChainAnswer, PictureAnswer, WhatIfLineName } from '../../api/types/whatif'
import { ReadFailure } from '../../components/ReadFailure'
import { whyMissing } from '../reasonWords'
import { useKept } from '../../pages/shell/kept'
import styles from '../../styles/whatIfWhy.module.css'
import { LineChoice, type ReadOn } from '../LineChoice'
import { ReadAt } from '../ReadAt'
import type { WhatIfPartProps } from '../part'
import { pricesTrustText } from '../pricesTrust'
import { type Asked, useAnswer } from '../useAnswer'
import { useInView } from '../useInView'
import { useIsWide } from '../useIsWide'
import { minuteOn, useLine } from '../useLine'
import { usePointed } from '../usePointed'
import { LiveChainNow } from './LiveChainNow'
import { MoreStrikes } from './MoreStrikes'
import { PriceTable } from './PriceTable'
import { SpreadChoice } from './SpreadChoice'
import { BEYOND, PRESS, type Strike, aroundTheMoney, hasBeyond, indexText, leavesNothing, unknownNotes } from './chainWords'
import { NOTHING, NO_SPREAD, spreadNotes } from './spreadWords'
import { useShownStrikes } from './useShownStrikes'

const ALL_COLUMNS_REM = 30
const START_BELOW = 'In small type below each price: the price at the start.'

function chainAsked(replay: string, { version }: PictureAnswer, times: number, line: string, ts: number): Asked {
  return { path: `/api/v1/replays/${replay}/what-if/chain?line=${line}&ts=${ts}&spread=${times}&version=${version}`, subject: `${replay} ${line} ${times}` }
}

function notesOn(rows: readonly Strike[], times: number, isWide: boolean) {
  const hasSpread = times > 0
  return [
    ...(hasBeyond(rows) ? [BEYOND] : []),
    ...unknownNotes(rows, { isWide, hasSpread }),
    ...(hasSpread ? spreadNotes(times, isWide) : isWide ? [] : [START_BELOW]),
    ...(hasSpread && leavesNothing(rows) ? [NOTHING] : []),
    PRESS,
    ...(hasSpread ? [] : [NO_SPREAD]),
  ]
}

function Prices({ chain, times, shown, onChart }: { chain: ChainAnswer; times: number } & Pick<WhatIfPartProps, 'shown' | 'onChart'>) {
  const { isWide, measure } = useIsWide(ALL_COLUMNS_REM)
  const near = aroundTheMoney(chain)
  const rows = useShownStrikes(near, chain.strikes)
  if (chain.strikes.length === 0) {
    const { missing = {} } = chain
    return (
      <p className={styles.held}>
        {missing.strikes === undefined ? 'No option had traded before the start, so there is no chain.' : `There is no chain at this minute: ${whyMissing(missing, 'strikes')}.`}
      </p>
    )
  }
  return (
    <div ref={measure} className={styles.block}>
      <PriceTable chain={chain} rows={rows} hasSpread={times > 0} isWide={isWide} shown={shown} onChart={onChart} />
      <MoreStrikes near={near.length} whole={chain.strikes.length} />
      {notesOn(rows, times, isWide).map((note) => (
        <p key={note} className={styles.small}>
          {note}
        </p>
      ))}
    </div>
  )
}

function ChainOnALine({ line, isSeen, session, offer, setting, picture, shown, onChart }: { line: WhatIfLineName; isSeen: boolean } & WhatIfPartProps) {
  const pointed = usePointed()
  const [times, setTimes] = useKept('whatif:spread', 0)
  const minute = picture && minuteOn(line, pointed, picture, setting)
  const query = useAnswer<ChainAnswer>(picture && minute && chainAsked(session.id, picture, times, line, minute.ts), isSeen)
  return (
    <>
      <SpreadChoice times={times} onTimes={setTimes} />
      {picture === null && <p className={styles.held}>The chain is read with the first picture.</p>}
      {picture && minute && <ReadAt line={line} minute={minute} picture={picture} trust={line === 'real' ? null : pricesTrustText(offer)} />}
      <ReadFailure what="The chain" query={query} />
      {query.data && (
        <>
          <p>{indexText(query.data)}</p>
          <Prices chain={query.data} times={times} shown={shown} onChart={onChart} />
        </>
      )}
    </>
  )
}

export function ChainPart(props: WhatIfPartProps) {
  const { session, setting, shown, onChart } = props
  const { line, offered, choose } = useLine(setting)
  const { isInView, watch } = useInView()
  const isRunning = session.live?.snapshot === false
  const [wantsLive, setWantsLive] = useKept('whatif:live chain', true)
  const isLive = isRunning && wantsLive
  const read = (on: ReadOn) => {
    setWantsLive(on === 'live')
    if (on !== 'live') {
      choose(on)
    }
  }
  return (
    <div ref={watch} className={styles.part}>
      <LineChoice<ReadOn> line={isLive ? 'live' : line} offered={isRunning ? ['live', ...offered] : offered} onLine={read} />
      {isLive ? (
        <LiveChainNow underlying={session.underlying} isSeen={isInView} shown={shown} onChart={onChart} />
      ) : (
        <ChainOnALine line={line} isSeen={isInView} {...props} />
      )}
    </div>
  )
}
