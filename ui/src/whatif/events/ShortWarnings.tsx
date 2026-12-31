import type { PictureAnswer, WhatIfOffer, WhatIfSetting } from '../../api/types/whatif'
import type { EventKind } from '../../api/types/whatifEvents'
import styles from '../../styles/whatIfEvents.module.css'
import { bandWarning } from '../straddleBand'
import { warningsFor } from './warnings'

export const BEHIND = 'What stands behind it'

export function ShortWarnings({ picture, onExplain }: { picture: PictureAnswer | null; onExplain: (kind: EventKind) => void }) {
  return warningsFor(picture).map(({ kind, head, rest }) => (
    <button key={kind} type="button" className={styles.short} title={`${head}${rest}`} onClick={() => onExplain(kind)}>
      <strong>{head}</strong>
      <span>{rest}</span>
    </button>
  ))
}

export function BandLine({ offer, setting, onExplain }: { offer: WhatIfOffer; setting: WhatIfSetting; onExplain: () => void }) {
  const warning = bandWarning(offer, setting)
  return warning === null ? null : (
    <button type="button" className={styles.short} title={warning.whole} onClick={onExplain}>
      <strong>{warning.head}</strong>
      <span>{warning.rest}</span>
    </button>
  )
}
