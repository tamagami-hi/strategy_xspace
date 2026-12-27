import type { ReactNode } from 'react'
import type { LiveStatus } from '../../api/types/live'
import type { DaySource } from '../../api/types/replay'
import styles from '../../styles/whatIfData.module.css'
import { isRunning } from '../../whatif/live/liveDay'
import { UNREAD, standWords } from '../../whatif/live/liveWords'
import { LiveSettings } from './LiveLine'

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
  isUnread: boolean
  isLive: boolean
  source: DaySource
  onHistory: () => void
  onLive: () => void
  onSource: (source: DaySource) => void
  children?: ReactNode
}

function whyShut(status: LiveStatus | undefined, isUnread: boolean) {
  if (status === undefined) {
    return isUnread ? UNREAD : null
  }
  return isRunning(status) ? null : standWords(status)
}

export function DataLine({ status, isUnread, isLive, source, onHistory, onLive, onSource, children }: DataLineProps) {
  const why = whyShut(status, isUnread)
  const isShut = !isLive && (status === undefined || why !== null)
  return (
    <div role="group" aria-label="The data" className={styles.line} data-live={isLive}>
      <div className={styles.choice}>
        <Choice chosen={!isLive} hint="Any past day that is held" onPress={onHistory}>
          Historical data
        </Choice>
        <Choice chosen={isLive} shut={isShut} hint={why ?? "Today's market as it runs"} onPress={onLive}>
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
      {!isLive && why !== null && (
        <div className={styles.facts}>
          <p role="status">{why}</p>
          {status?.state === 'off' && <LiveSettings status={status} />}
        </div>
      )}
      {!isLive && children}
    </div>
  )
}
