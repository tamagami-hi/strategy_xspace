import type { ReactNode } from 'react'
import type { ReplayState } from '../../api/types/replay'
import type { PictureAnswer, WhatIfOffer, WhatIfState } from '../../api/types/whatif'
import { istTime } from '../../format/time'
import { Clock } from '../../replay/Strip'
import styles from '../../styles/whatIf.module.css'
import { WAITING, leftOutWords, nearWords, notDrawnWords, testWords } from '../../whatif/words'

function pictureWords(picture: PictureAnswer | null, live: WhatIfState | null) {
  if (live?.refused) {
    return notDrawnWords(live.refused)
  }
  if (picture === null) {
    return live?.waiting ? WAITING : 'The picture is being drawn…'
  }
  const stands = `The picture stands on ${istTime(picture.minute_ts)}`
  const left = live !== null && live.left_out > 0 ? `, ${leftOutWords(live.left_out)}` : ''
  return live?.waiting ? `${stands}${left}. ${WAITING}` : `${stands}${left}`
}

export function StatusLine({
  ts,
  state,
  noSpot,
  live,
  picture,
  marks,
  children,
  warnings,
}: {
  ts: number
  state: ReplayState | null
  noSpot: string | null
  live: WhatIfState | null
  picture: PictureAnswer | null
  marks: WhatIfOffer['marks']
  children: ReactNode
  warnings: ReactNode
}) {
  const tested = testWords(marks)
  const near = live?.near && picture && live.near.ts > picture.minute_ts ? `The real price is ${nearWords(live.near, picture.paths)}` : null
  return (
    <div className={styles.status} role="group" aria-label="Where it stands">
      <Clock ts={ts} state={state} noSpot={noSpot} />
      <p className={styles.fact}>{pictureWords(picture, live)}</p>
      {children}
      {tested !== null && (
        <p className={styles.untested} title={tested[1]}>
          {tested[0]}
        </p>
      )}
      {warnings}
      {near !== null && <p className={styles.fact}>{near}</p>}
    </div>
  )
}
