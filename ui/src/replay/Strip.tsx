import type { ReplayState } from '../api/types/replay'
import { vixText } from '../format/numbers'
import { formatRupees } from '../format/rupees'
import { istSeconds } from '../format/time'
import styles from '../styles/replay.module.css'
import { LAYOUTS, type LayoutName } from './charts/layouts'
import { SPEEDS } from './speeds'

const WIDEST_MOTION = `Playing at ${Math.max(...SPEEDS)}x`

function spotText(state: ReplayState | null) {
  if (!state) {
    return ''
  }
  return state.spot_paise === null ? 'Spot unknown' : `Spot ${formatRupees(state.spot_paise)}`
}

function vixFact(state: ReplayState | null) {
  if (!state) {
    return ''
  }
  return state.vix_x100 === null ? 'VIX unknown' : `VIX ${vixText(state.vix_x100)}`
}

function motionText(state: ReplayState | null) {
  return state?.playing ? `Playing at ${state.speed}x` : 'Paused'
}

export function Clock({ ts, state }: { ts: number; state: ReplayState | null }) {
  return (
    <p className={styles.clock}>
      <span>
        <strong role="timer" aria-label="Replay clock" className={styles.time}>
          {istSeconds(ts)}
        </strong>{' '}
        <span className={styles.zone}>IST</span>
      </span>
      <span className={`${styles.fact} ${styles.spot}`}>{spotText(state)}</span>
      <span className={`${styles.fact} ${styles.vix}`}>{vixFact(state)}</span>
      <span className={styles.motion} data-playing={state?.playing ?? false} data-widest={WIDEST_MOTION}>
        <span>{motionText(state)}</span>
      </span>
    </p>
  )
}

const CELLS: Record<LayoutName, readonly string[]> = {
  one: ['M3 4h18v16H3z'],
  columns: ['M3 4h8v16H3z', 'M13 4h8v16h-8z'],
  rows: ['M3 4h18v7H3z', 'M3 13h18v7H3z'],
  three: ['M3 4h11v16H3z', 'M16 4h5v7h-5z', 'M16 13h5v7h-5z'],
  four: ['M3 4h8v7H3z', 'M13 4h8v7h-8z', 'M3 13h8v7H3z', 'M13 13h8v7h-8z'],
}

export function LayoutPicker({ layout, onLayout }: { layout: LayoutName; onLayout: (layout: LayoutName) => void }) {
  return (
    <div role="group" aria-label="Charts shown" className={styles.layouts}>
      {LAYOUTS.map(([name, label]) => (
        <button key={name} type="button" aria-label={label} title={label} aria-pressed={name === layout} onClick={() => onLayout(name)}>
          <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth={1.75} aria-hidden="true" focusable="false">
            {CELLS[name].map((path) => (
              <path key={path} d={path} />
            ))}
          </svg>
        </button>
      ))}
    </div>
  )
}

export function Either({ on, yes, no }: { on: boolean; yes: string; no: string }) {
  return (
    <span className={styles.either}>
      <span>{on ? yes : no}</span>
      <span aria-hidden="true">{on ? no : yes}</span>
    </span>
  )
}
