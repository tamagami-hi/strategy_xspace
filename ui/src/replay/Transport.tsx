import { type Ref, useState } from 'react'
import type { ReplayFill, ReplayGrid, ReplayState } from '../api/types/replay'
import { counted } from '../format/counts'
import { istSeconds } from '../format/time'
import styles from '../styles/replayTransport.module.css'
import { SPEEDS } from './speeds'
import type { ReplayMoves } from './useReplayMoves'

const JUMPS = [
  [-300, 'Back five minutes', '−5m'],
  [-60, 'Back one minute', '−1m'],
  [60, 'On one minute', '+1m'],
  [300, 'On five minutes', '+5m'],
] as const
const SECOND_MS = 1000
const PERCENT = 100

function placeIn(grid: ReplayGrid) {
  const span = grid.last_ts - grid.first_ts
  return (ts: number) => ((ts - grid.first_ts) / span) * PERCENT
}

function GapShades({ grid }: { grid: ReplayGrid }) {
  const place = placeIn(grid)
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

function FillTicks({ grid, fills }: { grid: ReplayGrid; fills: readonly ReplayFill[] }) {
  const place = placeIn(grid)
  const seen = new Map(fills.map((fill) => [`${fill.ts} ${fill.side}`, fill] as const))
  return [...seen].map(([key, { ts, side }]) => (
    <span key={key} aria-hidden data-side={side} className={styles.tick} style={{ left: `${place(ts)}%` }} />
  ))
}

function gridText({ seconds, gaps, step_seconds: step }: ReplayGrid) {
  const held = step === undefined ? `${counted(seconds, 'seconds')} captured` : `${counted(seconds, 'minutes')} of candles`
  return `${held}, ${counted(gaps.length, 'gaps')}`
}

function KeysText({ candles }: { candles: boolean }) {
  return (
    <>
      <kbd>Space</kbd> plays, <kbd>←</kbd> <kbd>→</kbd> move {candles ? 'a minute' : 'a second'}, with <kbd>Shift</kbd> {candles ? 'five minutes' : 'a minute'}.
    </>
  )
}

function StepButton({ candles, playing, onStep }: { candles: boolean; playing: boolean; onStep: () => void }) {
  const name = candles ? 'Step one minute' : 'Step one second'
  return (
    <button type="button" aria-label={name} title={name} disabled={playing} onClick={onStep}>
      {candles ? 'Step 1m' : '+1s'}
    </button>
  )
}

export function SeekSlider({
  grid,
  fills,
  ts,
  onSeek,
}: {
  grid: ReplayGrid
  fills: readonly ReplayFill[]
  ts: number
  onSeek: (ts: number) => void
}) {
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
      <FillTicks grid={grid} fills={fills} />
      <input
        type="range"
        aria-label="Seek"
        aria-valuetext={`${istSeconds(shown)} IST`}
        min={grid.first_ts}
        max={grid.last_ts}
        step={(grid.step_seconds ?? 1) * SECOND_MS}
        value={shown}
        onChange={(event) => setDraft(Number(event.target.value))}
        onPointerUp={commit}
        onPointerCancel={commit}
        onBlur={commit}
        onKeyUp={commit}
      />
    </div>
  )
}

export function Transport({
  grid,
  state,
  fills,
  moves,
  playRef,
}: {
  grid: ReplayGrid
  state: ReplayState | null
  fills: readonly ReplayFill[]
  moves: Omit<ReplayMoves, 'problem' | 'toggle'>
  playRef?: Ref<HTMLButtonElement>
}) {
  const ts = state?.ts ?? grid.first_ts
  const playing = state?.playing ?? false
  const candles = grid.step_seconds !== undefined && grid.step_seconds > 1
  const jump = ([seconds, name, text]: (typeof JUMPS)[number]) => (
    <button key={seconds} type="button" aria-label={name} title={name} onClick={() => moves.by(seconds)}>
      {text}
    </button>
  )
  return (
    <section className={styles.transport} aria-label="Controls">
      <div className={styles.moves}>
        {JUMPS.slice(0, 2).map(jump)}
        <button ref={playRef} type="button" data-variant="primary" className={styles.play} onClick={playing ? moves.pause : moves.play}>
          {playing ? 'Pause' : 'Play'}
        </button>
        <StepButton candles={candles} playing={playing} onStep={moves.step} />
        {JUMPS.slice(2).map(jump)}
      </div>
      <div role="group" aria-label="Speed" className={styles.speeds}>
        {SPEEDS.map((each) => (
          <button key={each} type="button" aria-pressed={each === state?.speed} onClick={() => moves.speed(each)}>
            {each}x
          </button>
        ))}
      </div>
      <div className={styles.timeline}>
        <span className={styles.edge}>{istSeconds(grid.first_ts)}</span>
        <SeekSlider grid={grid} fills={fills} ts={ts} onSeek={moves.seek} />
        <span className={styles.edge}>{istSeconds(grid.last_ts)}</span>
      </div>
      <p className={styles.gridText}>
        {gridText(grid)}. <KeysText candles={candles} />
        <span className={styles.key} data-shown={fills.length > 0}>
          {' ▲ buy, ▼ sell; point at a mark for its fills.'}
        </span>
      </p>
    </section>
  )
}
