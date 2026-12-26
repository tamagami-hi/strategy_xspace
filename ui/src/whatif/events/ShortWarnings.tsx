import type { EventKind } from '../../api/types/whatifEvents'
import styles from '../../styles/whatIfEvents.module.css'
import type { ShortWarning } from './warnings'

export const BEHIND = 'What stands behind it'

export function ShortWarnings({ warnings, onExplain }: { warnings: readonly ShortWarning[]; onExplain: (kind: EventKind) => void }) {
  return warnings.map(({ kind, head, rest }) => (
    <button key={kind} type="button" className={styles.short} data-several={warnings.length > 1} title={`${head}${rest}`} onClick={() => onExplain(kind)}>
      <strong>{head}</strong>
      <span>{rest}</span>
    </button>
  ))
}
