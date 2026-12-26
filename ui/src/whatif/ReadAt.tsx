import type { PictureAnswer, WhatIfLineName } from '../api/types/whatif'
import { istTime } from '../format/time'
import styles from '../styles/whatIfWhy.module.css'
import type { Minute } from './useLine'

function hint(line: WhatIfLineName, { isPointed }: Minute, now: number) {
  if (line === 'real') {
    return `The real day is read up to ${istTime(now)}, where the picture stands.`
  }
  return isPointed ? null : 'Point at a minute in a chart to read it there.'
}

export function ReadAt({ line, minute, picture, trust }: { line: WhatIfLineName; minute: Minute; picture: PictureAnswer; trust: string | null }) {
  const said = hint(line, minute, picture.minute_ts)
  return (
    <>
      {trust !== null && <p className={styles.held}>{trust}</p>}
      {said !== null && <p className={styles.small}>{said}</p>}
    </>
  )
}
