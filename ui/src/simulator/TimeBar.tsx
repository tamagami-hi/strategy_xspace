import { type KeyboardEvent, useState } from 'react'
import type { ReplayState } from '../api/types/replay'
import { istSeconds } from '../format/time'
import { Clock } from '../replay/Strip'
import { SPEEDS } from '../replay/speeds'
import { SeekSlider } from '../replay/Transport'
import type { ReplayMoves } from '../replay/useReplayMoves'
import type { ReplaySession } from '../replay/useReplaySession'
import { DayOption } from '../components/ExpiryMark'
import { type PickerDay, expiryOf } from '../replay/pickerDays'
import styles from '../styles/simulator.module.css'
import { neighbour, openable, typedSecond } from './days'

type Jump = readonly [seconds: number, name: string, text: string]

const BACK: readonly Jump[] = [
  [-3_600, 'Back one hour', '−1h'],
  [-1_800, 'Back 30 minutes', '−30m'],
  [-900, 'Back 15 minutes', '−15m'],
  [-300, 'Back 5 minutes', '−5m'],
  [-60, 'Back one minute', '−1m'],
]
const ON: readonly Jump[] = [
  [60, 'On one minute', '+1m'],
  [300, 'On 5 minutes', '+5m'],
  [900, 'On 15 minutes', '+15m'],
  [1_800, 'On 30 minutes', '+30m'],
  [3_600, 'On one hour', '+1h'],
]

function Step({ name, text, disabled = false, onPress }: { name: string; text: string; disabled?: boolean; onPress: () => void }) {
  return (
    <button type="button" aria-label={name} title={name} disabled={disabled} onClick={onPress}>
      {text}
    </button>
  )
}

function TimePicker({ date, ts, onSeek }: { date: string; ts: number; onSeek: (ts: number) => void }) {
  const [draft, setDraft] = useState<string | null>(null)
  const commit = () => {
    const second = draft === null ? null : typedSecond(date, draft)
    setDraft(null)
    if (second !== null) {
      onSeek(second)
    }
  }
  const pressed = (event: KeyboardEvent<HTMLInputElement>) => {
    if (event.key === 'Enter') {
      commit()
    }
  }
  return (
    <label className={styles.picker}>
      <span>Time</span>
      <input type="time" step={1} value={draft ?? istSeconds(ts)} onChange={(event) => setDraft(event.target.value)} onBlur={commit} onKeyDown={pressed} />
    </label>
  )
}

function DatePicker({ date, days, onDay }: { date: string; days: readonly PickerDay[]; onDay: (date: string) => void }) {
  const listed = openable(days)
  const shown = listed.some((day) => day.date === date) ? listed : [{ date, seconds: null, candles: null }, ...listed]
  return (
    <label className={styles.picker}>
      <span>Date</span>
      <select value={date} onChange={(event) => onDay(event.target.value)}>
        {shown.map((day) => (
          <DayOption key={day.date} date={day.date} expiry={expiryOf(day)} text={day.date} />
        ))}
      </select>
    </label>
  )
}

interface TimeBarProps {
  session: ReplaySession
  state: ReplayState
  moves: ReplayMoves
  days: readonly PickerDay[]
  onDay: (date: string) => void
}

export function TimeBar({ session, state, moves, days, onDay }: TimeBarProps) {
  const { grid, date } = session
  const before = neighbour(days, date, -1)
  const after = neighbour(days, date, 1)
  const jump = ([seconds, name, text]: Jump) => <Step key={name} name={name} text={text} onPress={() => moves.by(seconds)} />
  return (
    <div role="group" aria-label="Time" className={styles.timeBar}>
      <Clock ts={state.ts} state={state} />
      <div className={styles.steps}>
        <Step name="Back one day" text="−1d" disabled={before === null} onPress={() => before && onDay(before.date)} />
        <Step name="To the start of the day" text="SOD" onPress={() => void moves.seek(grid.first_ts)} />
        {BACK.map(jump)}
        <DatePicker date={date} days={days} onDay={onDay} />
        <TimePicker date={date} ts={state.ts} onSeek={(ts) => void moves.seek(ts)} />
        {ON.map(jump)}
        <Step name="To the end of the day" text="EOD" onPress={() => void moves.seek(grid.last_ts)} />
        <Step name="On one day" text="+1d" disabled={after === null} onPress={() => after && onDay(after.date)} />
      </div>
      <div className={styles.play}>
        <button type="button" data-variant="primary" onClick={state.playing ? moves.pause : moves.play}>
          {state.playing ? 'Pause' : 'Autoplay'}
        </button>
        <div role="group" aria-label="Speed" className={styles.speeds}>
          {SPEEDS.map((each) => (
            <button key={each} type="button" aria-pressed={each === state.speed} onClick={() => moves.speed(each)}>
              {each}x
            </button>
          ))}
        </div>
        <span className={styles.edge}>{istSeconds(grid.first_ts)}</span>
        <SeekSlider grid={grid} fills={[]} ts={state.ts} onSeek={moves.seek} />
        <span className={styles.edge}>{istSeconds(grid.last_ts)}</span>
      </div>
    </div>
  )
}
