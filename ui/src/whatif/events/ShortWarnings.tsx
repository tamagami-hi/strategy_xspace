import type { PictureAnswer } from '../../api/types/whatif'
import type { EventKind } from '../../api/types/whatifEvents'
import styles from '../../styles/whatIfEvents.module.css'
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
