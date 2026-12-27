import { useState } from 'react'
import { useMe } from '../../api/queries/admin'
import type { LiveStatus } from '../../api/types/live'
import { istTime } from '../../format/time'
import data from '../../styles/whatIfData.module.css'
import styles from '../../styles/whatIf.module.css'
import { rowOf } from '../../whatif/live/liveDay'
import { READING, missingWords, priceWords, settingsWaitedFor, settingsWords, snapshotWords, standWords } from '../../whatif/live/liveWords'
import { refusedWords } from '../../whatif/words'
import type { LiveDay } from './useLiveDay'

function IndexField({ status, underlying, onUnderlying }: { status: LiveStatus | undefined; underlying: string; onUnderlying: (name: string) => void }) {
  const rows = status?.underlyings ?? []
  const isListed = rows.some((each) => each.underlying === underlying)
  if (underlying === '') {
    return null
  }
  return (
    <select aria-label="Underlying" className={styles.underlying} value={underlying} onChange={(event) => onUnderlying(event.target.value)}>
      {!isListed && <option value={underlying}>{underlying}</option>}
      {rows.map(({ underlying: name, refused }) => (
        <option key={name} value={name} disabled={refused !== null}>
          {refused === null ? name : `${name}: ${refusedWords(refused)}`}
        </option>
      ))}
    </select>
  )
}

export function LiveLine({ day, onUnderlying }: { day: LiveDay; onUnderlying: (name: string) => void }) {
  const { status, underlying } = day
  const row = rowOf(status, underlying)
  const price = status === undefined ? null : priceWords(status)
  const missing = row === null ? null : missingWords(row)
  return (
    <>
      <IndexField status={status} underlying={underlying} onUnderlying={onUnderlying} />
      <div className={data.facts}>
        <p role="status" className={data.stand} data-state={status?.state} title={status?.since_ts ? `Live since ${istTime(status.since_ts)}` : undefined}>
          {status === undefined ? READING : standWords(status)}
        </p>
        {price !== null && <p>{price}</p>}
        {missing !== null && (
          <p className={data.missing} title={row?.missing_minutes.map(istTime).join(', ')}>
            {missing}
          </p>
        )}
        {status !== undefined && <LiveSettings status={status} />}
      </div>
    </>
  )
}

export function LiveSettings({ status }: { status: LiveStatus }) {
  const isAdmin = useMe().data?.user.role === 'admin'
  const [isOpen, setOpen] = useState(false)
  const words = settingsWords(status)
  if (!isAdmin || words === null) {
    return null
  }
  return (
    <>
      <p>
        {words}{' '}
        <button type="button" className={data.which} aria-expanded={isOpen} onClick={() => setOpen(!isOpen)}>
          Which?
        </button>
      </p>
      {isOpen && (
        <ul aria-label="Settings that live data waits for" className={data.settings}>
          {settingsWaitedFor(status).map(({ name, wrong }) => (
            <li key={name}>
              <code>{name}</code> {wrong}
            </li>
          ))}
        </ul>
      )}
    </>
  )
}

export function SnapshotLine({ day: { held, snapshot }, onReplay }: { day: LiveDay; onReplay: () => void }) {
  const date = held?.date ?? snapshot?.date
  if (date === undefined) {
    return null
  }
  const archive = snapshot?.date === date ? snapshot.archive : null
  return (
    <div className={`${data.facts} ${data.snapshot}`}>
      {snapshotWords({ date, archive }).map((words) => (
        <p key={words}>{words}</p>
      ))}
      {archive !== null && (
        <button type="button" onClick={onReplay}>
          Open the replay
        </button>
      )}
    </div>
  )
}
