import { counted } from '../format/counts'
import styles from '../styles/chain.module.css'
import type { MaxPain } from './maxPain'

const SPOT_UNKNOWN = 'The spot is unknown at this second, so nothing is shaded in the money.'
const OFF_AXIS = 'No strike is ATM: the spot lies more than half a strike gap beyond the listed strikes.'

function painUnknown({ strikePaise, read }: MaxPain) {
  if (read === 0) {
    return 'Max pain unknown: no strike has its open interest known on both sides.'
  }
  return strikePaise === null ? `Max pain unknown: no open interest on the ${counted(read, 'strikes')} read.` : null
}

export function ChainNotes({ spot, pain, offAxis }: { spot: number | null; pain: MaxPain; offAxis: boolean }) {
  const notes = [spot === null ? SPOT_UNKNOWN : null, offAxis ? OFF_AXIS : null, painUnknown(pain)].filter((note) => note !== null)
  return (
    <>
      {notes.map((note) => (
        <p key={note} className={styles.note}>
          {note}
        </p>
      ))}
    </>
  )
}
