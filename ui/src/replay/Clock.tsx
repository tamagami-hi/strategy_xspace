import type { ReplayState } from '../api/types/replay'
import { vixText } from '../format/numbers'
import { formatRupees } from '../format/rupees'
import { istSeconds } from '../format/time'
import styles from '../styles/replay.module.css'

function spotText(state: ReplayState | null) {
  if (!state) {
    return ''
  }
  return state.spot_paise === null ? 'Spot unknown at this second' : `Spot ${formatRupees(state.spot_paise)}`
}

function motionText(state: ReplayState | null) {
  return state?.playing ? `Playing at ${state.speed}x` : 'Paused'
}

export function Clock({ ts, state }: { ts: number; state: ReplayState | null }) {
  const vix = state?.vix_x100 ?? null
  return (
    <p className={styles.clock}>
      <span>
        <strong role="timer" aria-label="Replay clock" className={styles.time}>
          {istSeconds(ts)}
        </strong>{' '}
        <span className={styles.zone}>IST</span>
      </span>
      <span className={styles.fact}>{spotText(state)}</span>
      {vix !== null && <span className={styles.fact}>VIX {vixText(vix)}</span>}
      <span className={styles.motion} data-playing={state?.playing ?? false}>
        {motionText(state)}
      </span>
    </p>
  )
}
