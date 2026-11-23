import { useState } from 'react'
import type { ReplayGrid, ReplaySpeed } from '../api/types/replay'
import { counted } from '../format/counts'
import { istSeconds } from '../format/time'
import styles from '../styles/replay.module.css'

const SPEEDS: readonly ReplaySpeed[] = [1, 2, 5, 10, 30, 60]
const SECOND_MS = 1000
const PERCENT = 100

function GapShades({ grid }: { grid: ReplayGrid }) {
  const span = grid.last_ts - grid.first_ts
  const place = (ts: number) => ((ts - grid.first_ts) / span) * PERCENT
  return grid.gaps.map(([from, to]) => (
    <span
      key={from}
      aria-hidden
      data-testid="gap-shade"
      className={styles.gap}
      style={{ left: `${place(from)}%`, width: `${place(to) - place(from)}%` }}
    />
  ))
}

function gridText({ seconds, gaps }: ReplayGrid) {
  return `${counted(seconds, 'seconds')} captured, ${counted(gaps.length, 'gaps')}`
}

function SeekSlider({ grid, ts, onSeek }: { grid: ReplayGrid; ts: number; onSeek: (ts: number) => void }) {
  const [draft, setDraft] = useState<number | null>(null)
  const shown = draft ?? ts
  const commit = () => {
    if (draft !== null) {
      onSeek(draft)
      setDraft(null)
    }
  }
  return (
    <div className={styles.track}>
      <GapShades grid={grid} />
      <input
        type="range"
        aria-label="Seek"
        aria-valuetext={`${istSeconds(shown)} IST`}
        min={grid.first_ts}
        max={grid.last_ts}
        step={SECOND_MS}
        value={shown}
        onChange={(event) => setDraft(Number(event.target.value))}
        onPointerUp={commit}
        onKeyUp={commit}
      />
    </div>
  )
}

export function Controls({
  grid,
  ts,
  playing,
  speed,
  onPlay,
  onPause,
  onStep,
  onSpeed,
  onSeek,
}: {
  grid: ReplayGrid
  ts: number
  playing: boolean
  speed: ReplaySpeed | null
  onPlay: () => void
  onPause: () => void
  onStep: () => void
  onSpeed: (speed: ReplaySpeed) => void
  onSeek: (ts: number) => void
}) {
  return (
    <fieldset className={styles.controls}>
      <legend>Controls</legend>
      <div className={styles.transport}>
        <button type="button" data-variant="primary" onClick={playing ? onPause : onPlay}>
          {playing ? 'Pause' : 'Play'}
        </button>
        <button type="button" disabled={playing} onClick={onStep}>
          Step one second
        </button>
        <div role="group" aria-label="Speed" className={styles.speeds}>
          {SPEEDS.map((each) => (
            <button key={each} type="button" aria-pressed={each === speed} onClick={() => onSpeed(each)}>
              {each}x
            </button>
          ))}
        </div>
      </div>
      <SeekSlider grid={grid} ts={ts} onSeek={onSeek} />
      <p className={styles.grid}>{gridText(grid)}</p>
    </fieldset>
  )
}
