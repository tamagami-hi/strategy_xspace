import type { ChainAnswer, PictureAnswer } from '../../api/types/whatif'
import { ReadFailure } from '../../components/ReadFailure'
import { whyMissing } from '../reasonWords'
import { useKept } from '../../pages/shell/kept'
import styles from '../../styles/whatIfWhy.module.css'
import { LineChoice } from '../LineChoice'
import { ReadAt } from '../ReadAt'
import type { WhatIfPartProps } from '../part'
import { pricesTrustText } from '../pricesTrust'
import { type Asked, useAnswer } from '../useAnswer'
import { useInView } from '../useInView'
import { useIsWide } from '../useIsWide'
import { minuteOn, useLine } from '../useLine'
import { usePointed } from '../usePointed'
import { PriceTable } from './PriceTable'
import { SpreadChoice } from './SpreadChoice'
import { BEYOND, type Strike, aroundTheMoney, hasBeyond, indexText, leavesNothing, unknownNotes } from './chainWords'
import { NOTHING, NO_SPREAD, spreadNotes } from './spreadWords'

const ALL_COLUMNS_REM = 30
const START_BELOW = 'In small type below each price: the price at the start.'
const PRESS = 'A press on a price adds its chart.'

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
  const [isWhole, setWhole] = useKept('whatif:whole chain', false)
  const { isWide, measure } = useIsWide(ALL_COLUMNS_REM)
  const near = aroundTheMoney(chain)
  const rows = isWhole ? chain.strikes : near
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
      {near.length < chain.strikes.length && (
        <button type="button" className={styles.more} onClick={() => setWhole(!isWhole)}>
          {isWhole ? `Show the ${near.length} around the money` : `Show all ${chain.strikes.length} strikes`}
        </button>
      )}
      {notesOn(rows, times, isWide).map((note) => (
        <p key={note} className={styles.small}>
          {note}
        </p>
      ))}
    </div>
  )
}

export function ChainPart({ session, offer, setting, picture, shown, onChart }: WhatIfPartProps) {
  const { line, offered, choose } = useLine(setting)
  const pointed = usePointed()
  const { isInView, watch } = useInView()
  const [times, setTimes] = useKept('whatif:spread', 0)
  const minute = picture && minuteOn(line, pointed, picture, setting)
  const query = useAnswer<ChainAnswer>(picture && minute && chainAsked(session.id, picture, times, line, minute.ts), isInView)
  return (
    <div ref={watch} className={styles.part}>
      <LineChoice line={line} offered={offered} onLine={choose} />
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
    </div>
  )
}
