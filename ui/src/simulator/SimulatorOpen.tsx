import { type FormEvent, useState } from 'react'
import { hasOptionChain } from '../api/catalogue'
import { useUnderlyings } from '../api/queries/strategies'
import type { UnderlyingEntry } from '../api/types'
import type { NewReplay } from '../api/types/replay'
import { Problems } from '../pages/admin/Problems'
import { canReplay } from '../replay/DayBar'
import { CandleNote, DaySelect, NoChainNote, SourceSelect } from '../replay/DayChoice'
import { useDayChoice } from '../replay/useDayChoice'
import type { OpenAsked, ReplaySession } from '../replay/useReplaySession'
import replay from '../styles/replay.module.css'
import styles from '../styles/simulator.module.css'

export interface SimulatorSearch {
  date?: string
  underlying?: string
}

function Group({ label, entries }: { label: string; entries: readonly UnderlyingEntry[] }) {
  if (entries.length === 0) {
    return null
  }
  return (
    <optgroup label={label}>
      {entries.map((each) => (
        <option key={each.name} value={each.name}>
          {each.name}
        </option>
      ))}
    </optgroup>
  )
}

export function opening(date: string, underlying: string, candles: boolean): OpenAsked {
  const asked: NewReplay = candles ? { date, underlying, source: 'candles' } : { date, underlying }
  return { replay: asked, attached: null, plan: null }
}

function followed(kept: ReplaySession | null) {
  if (kept === null || kept.attached === null) {
    return null
  }
  return `Your replay of ${kept.date}, ${kept.underlying}, with ${kept.attached} is open on the Replay page: opening a day here closes it.`
}

interface OpenProps {
  search: SimulatorSearch
  kept: ReplaySession | null
  busy: boolean
  open: boolean
  onOpen: (asked: OpenAsked) => void
}

function OpenForm({ search, kept, busy, open, onOpen, offered }: OpenProps & { offered: UnderlyingEntry[] }) {
  const [underlying, setUnderlying] = useState(search.underlying ?? kept?.underlying ?? '')
  const entry = offered.find((each) => each.name === underlying)
  const day = useDayChoice(entry, search.date ?? kept?.date ?? '', true)
  const { date, source } = day
  const submit = (event: FormEvent) => {
    event.preventDefault()
    if (entry && source !== null) {
      onOpen(opening(date, underlying, source === 'candles'))
    }
  }
  const note = followed(kept)
  return (
    <form className={replay.form} aria-label="Open a day" hidden={!open} onSubmit={submit}>
      {note && <p className={styles.note}>{note}</p>}
      <div className={replay.dayRow} data-sources={day.sources.length}>
        <label>
          Underlying
          <select value={entry ? underlying : ''} onChange={(event) => setUnderlying(event.target.value)}>
            <option value="">choose one</option>
            <Group label="Indices, with their option chains" entries={offered.filter(hasOptionChain)} />
            <Group label="F&O stocks" entries={offered.filter((each) => !hasOptionChain(each))} />
          </select>
        </label>
        <DaySelect choice={day} />
        <SourceSelect choice={day} />
        <button type="submit" data-variant="primary" disabled={entry === undefined || source === null || busy}>
          Open the day
        </button>
      </div>
      <NoChainNote choice={day} />
      <CandleNote choice={day} />
      <Problems error={day.problem} />
    </form>
  )
}

export function SimulatorOpen(props: OpenProps) {
  const catalogue = useUnderlyings()
  if (catalogue.data === undefined) {
    return catalogue.isError ? (
      <Problems error={catalogue.error} />
    ) : (
      <p role="status" aria-label="Reading the underlyings" className={styles.note}>
        Reading the underlyings…
      </p>
    )
  }
  return (
    <div className={replay.dayBar} hidden={!props.open}>
      <OpenForm {...props} offered={catalogue.data.underlyings.filter(canReplay)} />
    </div>
  )
}
