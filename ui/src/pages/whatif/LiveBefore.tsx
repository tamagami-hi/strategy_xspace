import { ReadFailure } from '../../components/ReadFailure'
import styles from '../../styles/whatIf.module.css'
import { CLOSED_TODAY, FIRST_MINUTE_WAITS, NOT_KEPT, TRIED_AGAIN, WHAT_LIVE_DOES, firstPictureWords } from '../../whatif/live/liveWords'
import { NOT_TESTED, whyNothingIsOffered } from '../../whatif/words'
import { Problems } from '../admin/Problems'
import type { LiveDay } from './useLiveDay'

function waitsFor({ status, row, canOpen, waits }: LiveDay) {
  if (waits !== null) {
    return firstPictureWords(waits)
  }
  if (canOpen || status?.state !== 'live') {
    return null
  }
  return row === null ? NOT_KEPT : FIRST_MINUTE_WAITS
}

export function LiveBefore({ day, problem }: { day: LiveDay; problem: Error | null }) {
  const { offered, closes, canOpen, open } = day
  const waits = waitsFor(day)
  const nothing = whyNothingIsOffered(offered.data)
  const mayRetry = problem !== null && canOpen && problem.message !== CLOSED_TODAY
  return (
    <div className={styles.before}>
      <Problems error={problem} />
      {mayRetry && (
        <button type="button" onClick={open}>
          Try again
        </button>
      )}
      {mayRetry && day.isRunning && <p>{TRIED_AGAIN}</p>}
      <ReadFailure what="What can be started" query={offered} />
      {nothing !== null && <p role="status">{nothing}</p>}
      {waits !== null && <p>{waits}</p>}
      {closes !== null && (
        <>
          <p>{closes}</p>
          <button type="button" data-variant="primary" onClick={open}>
            Close it and go live
          </button>
        </>
      )}
      <p>{WHAT_LIVE_DOES}</p>
      <p className={styles.untested}>{NOT_TESTED}</p>
    </div>
  )
}
