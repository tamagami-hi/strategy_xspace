import { standInsHead } from '../format/standIns'
import styles from '../styles/standIns.module.css'
import { WarningIcon } from './icons'

export function StandIns({ notes, isRun = false }: { notes: readonly string[]; isRun?: boolean }) {
  if (notes.length === 0) {
    return null
  }
  return (
    <div role="note" aria-label="Lot sizes and charges that stand in" className={styles.standIns}>
      <WarningIcon />
      <div>
        <p>{standInsHead(notes, isRun)}</p>
        <ul>
          {notes.map((note) => (
            <li key={note}>{note}</li>
          ))}
        </ul>
      </div>
    </div>
  )
}
