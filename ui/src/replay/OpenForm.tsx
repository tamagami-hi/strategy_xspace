import { type FormEvent, useState } from 'react'
import { ApiError } from '../api/client'
import { useMarketDays } from '../api/queries/replay'
import { useUnderlyings } from '../api/queries/strategies'
import type { UnderlyingEntry } from '../api/types'
import type { Instrument, MarketDay } from '../api/types/replay'
import { Problems } from '../pages/admin/Problems'
import styles from '../styles/replay.module.css'
import { StrategyPicker } from './StrategyPicker'
import type { OpenAsked } from './useReplaySession'
import { useStrategyChoice } from './useStrategyChoice'

export interface ReplaySearch {
  date?: string
  underlying?: string
  run?: string
}

function sourceOf({ kind, name }: UnderlyingEntry) {
  return kind === 'stock' ? 'stocks' : `index:${name}`
}

function spotKindOf({ kind }: UnderlyingEntry): Instrument['kind'] {
  return kind === 'stock' ? 'EQ' : 'IDX'
}

function dayText({ date, in_store: stored, axis_trusted: trusted }: MarketDay) {
  if (!trusted) {
    return `${date} (axis untrusted, left out)`
  }
  return stored ? date : `${date} (read from the archive)`
}

function newestFirst(days: MarketDay[]) {
  return days.toSorted((left, right) => right.date.localeCompare(left.date))
}

export function OpenForm({
  search,
  busy,
  onOpen,
}: {
  search: ReplaySearch
  busy: boolean
  onOpen: (asked: OpenAsked) => void
}) {
  const catalogue = useUnderlyings()
  const [underlying, setUnderlying] = useState(search.underlying ?? '')
  const [date, setDate] = useState(search.date ?? '')
  const entry = catalogue.data?.underlyings.find((each) => each.name === underlying)
  const days = useMarketDays(entry ? sourceOf(entry) : null)
  const choice = useStrategyChoice(search.run)
  const listed = newestFirst(days.data?.days ?? [])
  const unlisted = days.error instanceof ApiError && days.error.status === 404
  const untrusted = unlisted && (entry?.untrusted_days.includes(date) ?? false)
  const usable = unlisted ? date !== '' && !untrusted : listed.some((day) => day.date === date && day.axis_trusted)
  const { strategy, name, ready } = choice.attachment
  const submit = (event: FormEvent) => {
    event.preventDefault()
    if (entry) {
      const replay = { date, underlying, ...(strategy ? { strategy } : {}) }
      onOpen({ replay, spotKind: spotKindOf(entry), attached: name })
    }
  }
  return (
    <form className={styles.form} onSubmit={submit}>
      <div className={styles.row}>
        <label>
          Underlying
          <select value={underlying} onChange={(event) => setUnderlying(event.target.value)}>
            <option value="">choose one</option>
            {(catalogue.data?.underlyings ?? []).map((each) => (
              <option key={each.name} value={each.name}>
                {each.name}
              </option>
            ))}
          </select>
        </label>
        <label>
          Day
          {unlisted ? (
            <input type="date" value={date} onChange={(event) => setDate(event.target.value)} />
          ) : (
            <select value={date} onChange={(event) => setDate(event.target.value)}>
              <option value="">choose one</option>
              {listed.map((day) => (
                <option key={day.date} value={day.date} disabled={!day.axis_trusted}>
                  {dayText(day)}
                </option>
              ))}
            </select>
          )}
        </label>
      </div>
      {unlisted && <p className={styles.note}>The list of days is not served yet: type the day.</p>}
      {untrusted && <p className={styles.problem}>{`${date}: its strike axis is untrusted, so it is left out`}</p>}
      <StrategyPicker choice={choice} fromRun={search.run !== undefined} />
      <Problems error={catalogue.error ?? (unlisted ? null : days.error)} />
      <div>
        <button type="submit" disabled={!usable || !ready || busy}>
          Watch the day
        </button>
      </div>
    </form>
  )
}
