import { type FormEvent, useId, useState } from 'react'
import type { ShareMover } from '../../api/types/whatifShare'
import { ReadFailure } from '../../components/ReadFailure'
import styles from '../../styles/whatIfLines.module.css'
import type { WhatIfPartProps } from '../part'
import { type ShareMove, useMovers, useShareHour, useShareMove } from '../useShareHour'
import { NO_OPTIONS, hourWords, moverName, plainPercent, pricesEnd, shareRefusedWords } from './shareWords'

const STEP = 0.1
const FIRST_PERCENT = '-1'
const HUNDREDTHS = 100
const NO_MOVE = 'Give a move in percent, below 0 for a fall.'

function moveOf({ of, furthest_percent: furthest }: ShareMover, typed: string): ShareMove | string {
  const percent = Math.round(Number(typed) * HUNDREDTHS) / HUNDREDTHS
  if (typed.trim() === '' || !Number.isFinite(percent) || percent === 0) {
    return NO_MOVE
  }
  return furthest !== null && Math.abs(percent) > furthest ? `The largest move that was tested is ${plainPercent(furthest)}, up or down.` : { of, percent }
}

function Ask({ movers, shown, onMove }: { movers: readonly ShareMover[]; shown: ShareMove | null; onMove: (move: ShareMove | null) => void }) {
  const problemId = useId()
  const [chosen, setChosen] = useState(shown?.of ?? movers[0].of)
  const [typed, setTyped] = useState(shown === null ? FIRST_PERCENT : String(shown.percent))
  const [problem, setProblem] = useState<string | null>(null)
  const mover = movers.find(({ of }) => of === chosen) ?? movers[0]
  const { refused, furthest_percent: furthest } = mover
  const ends = pricesEnd(mover)
  const send = (event: FormEvent) => {
    event.preventDefault()
    const read = moveOf(mover, typed)
    setProblem(typeof read === 'string' ? read : null)
    if (typeof read !== 'string') {
      onMove(read)
    }
  }
  return (
    <form className={styles.form} noValidate onSubmit={send}>
      <div className={styles.pair}>
        <label>
          What moves
          <select
            value={mover.of}
            onChange={(event) => {
              setProblem(null)
              setChosen(event.target.value)
              onMove(null)
            }}
          >
            {movers.map((each) => (
              <option key={each.of} value={each.of}>
                {moverName(each)}
              </option>
            ))}
          </select>
        </label>
        {refused === null && (
          <label>
            Percent within the hour
            <input
              type="number"
              step={STEP}
              min={furthest === null ? undefined : -furthest}
              max={furthest ?? undefined}
              inputMode="decimal"
              value={typed}
              onChange={(event) => {
                setProblem(null)
                setTyped(event.target.value)
              }}
              {...(problem === null ? {} : { 'aria-invalid': true, 'aria-describedby': problemId })}
            />
          </label>
        )}
      </div>
      {refused === null && furthest !== null && <p className={styles.note}>{`Up to ${plainPercent(furthest)} either way: the largest move that was tested.`}</p>}
      {ends !== null && <p className={styles.note}>{ends}</p>}
      {refused === null ? <button type="submit">Show it</button> : <p>{shareRefusedWords(refused)}</p>}
      {shown !== null && (
        <button type="button" onClick={() => onMove(null)}>
          Take it off
        </button>
      )}
      {problem !== null && (
        <p id={problemId} role="alert" className={styles.problem}>
          {problem}
        </p>
      )}
    </form>
  )
}

export function ShareMoves({ session, offer, picture }: WhatIfPartProps) {
  const [move, setMove] = useShareMove(session.id)
  const version = picture?.version ?? null
  const movers = useMovers(session.id, version, offer.shares)
  const hour = useShareHour(session.id, version, offer.shares ? move : null)
  if (!offer.shares) {
    return null
  }
  const asked = hour.data?.asked ?? null
  const isShut = movers.data?.movers.some(({ of, refused }) => of === asked?.of && refused !== null) === true
  const words = hour.data === undefined || asked === null ? [] : hourWords(hour.data, asked, session.underlying)
  return (
    <section className={styles.figures} aria-label="If a share moves">
      <h3 className={styles.closestTitle}>If a share moves</h3>
      <ReadFailure what="The shares" query={movers} />
      {movers.data !== undefined && movers.data.movers.length > 0 && <Ask movers={movers.data.movers} shown={move} onMove={setMove} />}
      {movers.data?.movers.length === 0 && <p>No list of weights names a share for this day.</p>}
      <ReadFailure what="The answer" query={hour} />
      {asked !== null && asked.missing !== null && !isShut && <p>{shareRefusedWords(asked.missing)}</p>}
      {words.map((each) => (
        <p key={each}>{each}</p>
      ))}
      <p className={styles.note}>{NO_OPTIONS}</p>
    </section>
  )
}
