import type { FormEvent } from 'react'
import type { UnderlyingEntry } from '../../api/types'
import type { DaySource } from '../../api/types/replay'
import type { WhatIfOffer } from '../../api/types/whatif'
import { DayOption } from '../../components/ExpiryMark'
import { byYear } from '../../replay/pickerDays'
import styles from '../../styles/whatIf.module.css'
import type { Question } from '../../whatif/address'
import { startDays, whyNoStart } from './startDays'

function DayField({ offer, date, source, onDate }: { offer: WhatIfOffer; date: string; source: DaySource; onDate: (date: string) => void }) {
  const expiries = new Set(offer.expiry_days)
  return (
    <select aria-label="Day" className={styles.day} value={date} onChange={(event) => onDate(event.target.value)}>
      <option value="">Day</option>
      {byYear(startDays(offer, source)).map(([year, days]) => (
        <optgroup key={year} label={year}>
          {days.map(({ date: day, refused }) => (
            <DayOption key={day} date={day} expiry={expiries.has(day) ? day : null} text={refused === null ? day : `${day}: ${refused}`} disabled={refused !== null} />
          ))}
        </optgroup>
      ))}
    </select>
  )
}

export function QuestionForm({
  entries,
  offer,
  question,
  busy,
  begun,
  onQuestion,
  onStart,
}: {
  entries: readonly UnderlyingEntry[]
  offer: WhatIfOffer | undefined
  question: Question
  busy: boolean
  begun: boolean
  onQuestion: (question: Question) => void
  onStart: () => void
}) {
  const { underlying, date, minute, source } = question
  const ready = offer !== undefined && offer.rule !== null ? offer : null
  const why = ready === null ? null : whyNoStart(ready, question)
  const submit = (event: FormEvent) => {
    event.preventDefault()
    if (ready !== null && why === null && !busy) {
      onStart()
    }
  }
  return (
    <form className={styles.question} aria-label="The question" onSubmit={submit}>
      <select aria-label="Underlying" className={styles.underlying} value={underlying} onChange={(event) => onQuestion({ ...question, underlying: event.target.value, date: '' })}>
        {entries.map((each) => (
          <option key={each.name} value={each.name}>
            {each.name}
          </option>
        ))}
      </select>
      {ready !== null && (
        <>
          <DayField offer={ready} date={date} source={source} onDate={(next) => onQuestion({ ...question, date: next })} />
          <input
            type="time"
            aria-label="Minute"
            className={styles.minute}
            min={ready.starts.first}
            max={ready.starts.last}
            step={ready.starts.every_minutes * 60}
            value={minute}
            onChange={(event) => onQuestion({ ...question, minute: event.target.value })}
          />
          <button type="submit" data-variant={begun ? undefined : 'primary'} aria-disabled={why !== null || busy} title={why ?? (busy ? 'It is being opened' : undefined)}>
            Start
          </button>
        </>
      )}
    </form>
  )
}
