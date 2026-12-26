import type { ChainAnswer, PictureAnswer } from '../../api/types/whatif'
import { ReadFailure } from '../../components/ReadFailure'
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
import { BEYOND, aroundTheMoney, hasBeyond, indexText, unknownNotes } from './chainWords'

const ALL_COLUMNS_REM = 30
const NO_SPREAD = 'Without the spread: whoever buys pays more, whoever sells gets less.'
const START_BELOW = 'In small type below each price: the price at the start.'
const PRESS = 'A press on a price adds its chart.'

function chainAsked(replay: string, { version }: PictureAnswer, line: string, ts: number): Asked {
  return { path: `/api/v1/replays/${replay}/what-if/chain?line=${line}&ts=${ts}&spread=0&version=${version}`, subject: `${replay} ${line}` }
}

function Prices({ chain, shown, onChart }: { chain: ChainAnswer } & Pick<WhatIfPartProps, 'shown' | 'onChart'>) {
  const [isWhole, setWhole] = useKept('whatif:whole chain', false)
  const { isWide, measure } = useIsWide(ALL_COLUMNS_REM)
  const near = aroundTheMoney(chain)
  const rows = isWhole ? chain.strikes : near
  if (chain.strikes.length === 0) {
    return <p className={styles.held}>No option had traded before the start, so there is no chain.</p>
  }
  return (
    <div ref={measure} className={styles.block}>
      <PriceTable chain={chain} rows={rows} isWide={isWide} shown={shown} onChart={onChart} />
      {near.length < chain.strikes.length && (
        <button type="button" className={styles.more} onClick={() => setWhole(!isWhole)}>
          {isWhole ? `Show the ${near.length} around the money` : `Show all ${chain.strikes.length} strikes`}
        </button>
      )}
      {hasBeyond(rows) && <p className={styles.small}>{BEYOND}</p>}
      {unknownNotes(rows, isWide).map((note) => (
        <p key={note} className={styles.small}>
          {note}
        </p>
      ))}
      <p className={styles.small}>{isWide ? PRESS : `${START_BELOW} ${PRESS}`}</p>
      {!chain.spread_added && <p className={styles.small}>{NO_SPREAD}</p>}
    </div>
  )
}

export function ChainPart({ session, offer, setting, picture, shown, onChart }: WhatIfPartProps) {
  const { line, offered, choose } = useLine(setting)
  const pointed = usePointed()
  const { isInView, watch } = useInView()
  const minute = picture && minuteOn(line, pointed, picture, setting)
  const query = useAnswer<ChainAnswer>(picture && minute && chainAsked(session.id, picture, line, minute.ts), isInView)
  return (
    <div ref={watch} className={styles.part}>
      <LineChoice line={line} offered={offered} onLine={choose} />
      {picture === null && <p className={styles.held}>The chain is read with the first picture.</p>}
      {picture && minute && <ReadAt line={line} minute={minute} picture={picture} trust={line === 'real' ? null : pricesTrustText(offer)} />}
      <ReadFailure what="The chain" query={query} />
      {query.data && (
        <>
          <p>{indexText(query.data)}</p>
          <Prices chain={query.data} shown={shown} onChart={onChart} />
        </>
      )}
    </div>
  )
}
