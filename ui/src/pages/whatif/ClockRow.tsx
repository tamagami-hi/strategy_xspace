import type { Ref } from 'react'
import type { ReplayFill, ReplayGrid, ReplaySpeed, ReplayState } from '../../api/types/replay'
import { SeekSlider } from '../../replay/Transport'
import { SPEEDS } from '../../replay/speeds'
import type { ReplayMoves } from '../../replay/useReplayMoves'
import styles from '../../styles/whatIf.module.css'

const MINUTE = 60
const NO_FILLS: readonly ReplayFill[] = []

export function ClockRow({ grid, state, moves, playRef }: { grid: ReplayGrid; state: ReplayState | null; moves: ReplayMoves; playRef: Ref<HTMLButtonElement> }) {
  const playing = state?.playing ?? false
  return (
    <section className={styles.clock} aria-label="The clock">
      <button ref={playRef} type="button" data-variant="primary" className={styles.play} title="Space plays and stops" onClick={playing ? moves.pause : moves.play}>
        {playing ? 'Pause' : 'Play'}
      </button>
      <button type="button" aria-label="Back one minute" title="Back one minute, or the left arrow key" onClick={() => moves.by(-MINUTE)}>
        −1m
      </button>
      <button type="button" aria-label="On one minute" title="On one minute, or the right arrow key" onClick={() => moves.by(MINUTE)}>
        +1m
      </button>
      <select aria-label="Speed" value={state?.speed ?? SPEEDS[0]} onChange={(event) => moves.speed(Number(event.target.value) as ReplaySpeed)}>
        {SPEEDS.map((each) => (
          <option key={each} value={each}>
            {each}x
          </option>
        ))}
      </select>
      <div className={styles.bar}>
        <SeekSlider grid={grid} fills={NO_FILLS} ts={state?.ts ?? grid.first_ts} onSeek={(ts) => void moves.seek(ts)} />
      </div>
    </section>
  )
}
