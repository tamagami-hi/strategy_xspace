import type { ReactNode } from 'react'
import type { LiveStatus } from '../../api/types/live'
import type { DaySource } from '../../api/types/replay'
import styles from '../../styles/whatIfData.module.css'
import { LiveNotes } from './LiveLine'

const BY: readonly (readonly [DaySource, string, string])[] = [
  ['seconds', 'By the second', 'The archive: every second of the days it holds'],
  ['candles', 'By the minute', 'The candles: one price a minute, over many more years'],
]

function Choice({ chosen, shut, hint, onPress, children }: { chosen: boolean; shut?: boolean; hint: string; onPress: () => void; children: ReactNode }) {
  return (
    <button type="button" aria-pressed={chosen} aria-disabled={shut} title={hint} onClick={shut ? undefined : onPress}>
      {children}
    </button>
  )
}

export interface DataLineProps {
  status: LiveStatus | undefined
  shut: string | null
  isLive: boolean
  source: DaySource
  onHistory: () => void
  onLive: () => void
  onSource: (source: DaySource) => void
  children?: ReactNode
}

export function DataLine({ status, shut, isLive, source, onHistory, onLive, onSource, children }: DataLineProps) {
  const isShut = !isLive && (status === undefined || shut !== null)
  return (
    <div role="group" aria-label="The data" className={styles.line} data-live={isLive}>
      <div className={styles.choice}>
        <Choice chosen={!isLive} hint="Any past day that is held" onPress={onHistory}>
          Historical data
        </Choice>
        <Choice chosen={isLive} shut={isShut} hint={shut ?? "Today's market as it runs"} onPress={onLive}>
          Live data
        </Choice>
      </div>
      {!isLive && (
        <div className={styles.choice}>
          {BY.map(([each, name, hint]) => (
            <Choice key={each} chosen={source === each} hint={hint} onPress={() => onSource(each)}>
              {name}
            </Choice>
          ))}
        </div>
      )}
      {isLive && children}
      {!isLive && shut !== null && (
        <div className={styles.facts}>
          <p role="status">{shut}</p>
          {status !== undefined && <LiveNotes status={status} />}
        </div>
      )}
      {!isLive && children}
    </div>
  )
}
