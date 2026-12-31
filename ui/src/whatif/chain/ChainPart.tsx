import type { ReactNode } from 'react'
import type { ChainAnswer, PictureAnswer, WhatIfLineName } from '../../api/types/whatif'
import { ReadFailure } from '../../components/ReadFailure'
import { istTime } from '../../format/time'
import { whyMissing } from '../reasonWords'
import { useKept } from '../../pages/shell/kept'
import styles from '../../styles/whatIfWhy.module.css'
import { LineChoice } from '../LineChoice'
import { ReadAt } from '../ReadAt'
import { openingOf } from '../early'
import type { WhatIfPartProps } from '../part'
import { pricesTrustText } from '../pricesTrust'
import { type Asked, useAnswer } from '../useAnswer'
import { useInView } from '../useInView'
import { useIsWide } from '../useIsWide'
import { type Minute, minuteOn, passedMinute, useLine } from '../useLine'
import { usePointed, usePointing } from '../usePointed'
import { LiveChainNow } from './LiveChainNow'
import { MoreStrikes } from './MoreStrikes'
import { PriceTable } from './PriceTable'
import { SpreadChoice } from './SpreadChoice'
import { BEYOND, PRESS, type Strike, THE_START, aroundTheMoney, hasBeyond, indexText, leavesNothing, unknownNotes } from './chainWords'
import { NOTHING, NO_SPREAD, spreadNotes } from './spreadWords'
import { useShownStrikes } from './useShownStrikes'

const ALL_COLUMNS_REM = 30
const BELOW = 'In small type below each price: the price at'

function chainAsked(replay: string, { version }: PictureAnswer, times: number, line: string, ts: number): Asked {
  return { path: `/api/v1/replays/${replay}/what-if/chain?line=${line}&ts=${ts}&spread=${times}&version=${version}`, subject: `${replay} ${line} ${times}` }
}

function notesOn(rows: readonly Strike[], times: number, isWide: boolean, beside: string) {
  const hasSpread = times > 0
  return [
    ...(hasBeyond(rows) ? [BEYOND] : []),
    ...unknownNotes(rows, { isWide, hasSpread, beside }),
    ...(hasSpread ? spreadNotes(times, isWide) : isWide ? [] : [`${BELOW} ${beside}.`]),
    ...(hasSpread && leavesNothing(rows) ? [NOTHING] : []),
    PRESS,
    ...(hasSpread ? [] : [NO_SPREAD]),
  ]
}

function Prices({ chain, times, beside, shown, onChart }: { chain: ChainAnswer; times: number; beside: string } & Pick<WhatIfPartProps, 'shown' | 'onChart'>) {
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
      <PriceTable chain={chain} rows={rows} beside={beside} hasSpread={times > 0} isWide={isWide} shown={shown} onChart={onChart} />
      <MoreStrikes near={near.length} whole={chain.strikes.length} />
      {notesOn(rows, times, isWide, beside).map((note) => (
        <p key={note} className={styles.small}>
          {note}
        </p>
      ))}
    </div>
  )
}

interface OnALine extends WhatIfPartProps {
  line: WhatIfLineName
  minute: Minute | null
  isSeen: boolean
  meanwhile: ReactNode
}

function ChainOnALine({ line, minute, isSeen, meanwhile, session, offer, picture, shown, onChart }: OnALine) {
  const [times, setTimes] = useKept('whatif:spread', 0)
  const query = useAnswer<ChainAnswer>(picture && minute && chainAsked(session.id, picture, times, line, minute.ts), isSeen)
  const beside = picture !== null && minute !== null && minute.ts < picture.minute_ts ? istTime(picture.minute_ts) : THE_START
  if (meanwhile !== null && query.data === undefined && !query.isError) {
    return meanwhile
  }
  return (
    <>
      <SpreadChoice times={times} onTimes={setTimes} />
      {picture === null && <p className={styles.held}>The chain is read with the first picture.</p>}
      {picture && minute && <ReadAt line={line} minute={minute} picture={picture} trust={line === 'real' ? null : pricesTrustText(offer)} />}
      <ReadFailure what="The chain" query={query} />
      {query.data && (
        <>
          <p>{indexText(query.data)}</p>
          <Prices chain={query.data} times={times} beside={beside} shown={shown} onChart={onChart} />
        </>
      )}
    </>
  )
}

export function ChainPart(props: WhatIfPartProps) {
  const { session, setting, picture, shown, onChart } = props
  const { line: chosen, offered, choose } = useLine(setting)
  const { isInView, watch } = useInView()
  const [pointed, pointing] = [usePointed(), usePointing()]
  const isRunning = session.live?.snapshot === false
  const [isUntouched, setUntouched] = useKept('whatif:chain untouched', true)
  const line = isRunning && isUntouched ? 'real' : chosen
  const passed = passedMinute(pointing, picture?.minute_ts ?? null, openingOf(session))
  const isReal = isRunning && line === 'real'
  const minute = isReal ? (passed === null ? null : { ts: passed, isPointed: true }) : picture && minuteOn(line, pointed, picture, setting)
  const read = (on: WhatIfLineName) => {
    setUntouched(false)
    choose(on)
  }
  const market = isReal ? <LiveChainNow underlying={session.underlying} isSeen={isInView} shown={shown} onChart={onChart} /> : null
  return (
    <div ref={watch} className={styles.part}>
      <LineChoice line={line} offered={offered} onLine={read} />
      {isReal && minute === null ? market : <ChainOnALine {...props} line={line} minute={minute} isSeen={isInView} meanwhile={market} />}
    </div>
  )
}
