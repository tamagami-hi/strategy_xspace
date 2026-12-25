import { useState } from 'react'
import { standInsHead } from '../format/standIns'
import styles from '../styles/standIns.module.css'
import { WarningIcon } from './icons'

const FOLDED_AT = 5

export function StandIns({ notes, isRun = false }: { notes: readonly string[]; isRun?: boolean }) {
  const [isWhole, setIsWhole] = useState(false)
  if (notes.length === 0) {
    return null
  }
  const shown = isWhole ? notes : notes.slice(0, FOLDED_AT)
  return (
    <div role="note" aria-label="Lot sizes and charges that stand in" className={styles.standIns}>
      <WarningIcon />
      <div>
        <p>{standInsHead(notes, isRun)}</p>
        <ul>
          {shown.map((note) => (
            <li key={note}>{note}</li>
          ))}
        </ul>
        {notes.length > FOLDED_AT && (
          <button type="button" aria-expanded={isWhole} onClick={() => setIsWhole(!isWhole)}>
            {isWhole ? `Show the first ${FOLDED_AT}` : `Show all ${notes.length}`}
          </button>
        )}
      </div>
    </div>
  )
}
