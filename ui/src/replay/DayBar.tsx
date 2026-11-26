import { type FormEvent, useEffect, useId, useState } from 'react'
import { useMarketDays } from '../api/queries/replay'
import { useUnderlyings } from '../api/queries/strategies'
import type { UnderlyingEntry } from '../api/types'
import type { MarketDay } from '../api/types/replay'
import { Problems } from '../pages/admin/Problems'
import styles from '../styles/replay.module.css'
import { StrategySelect, StrategySettings } from './StrategyPicker'
import type { OpenAsked, ReplaySession } from './useReplaySession'
import { useStrategyChoice } from './useStrategyChoice'

export interface ReplaySearch {
  date?: string
  underlying?: string
  run?: string
}

function hasChain({ kind, instruments }: UnderlyingEntry) {
  return kind === 'index' && instruments.some((each) => each.instrument === 'options')
}

function canReplay(entry: UnderlyingEntry) {
  return hasChain(entry) || (entry.kind === 'stock' && entry.instruments.some((each) => each.instrument === 'equity'))
}

function daysOf(entry: UnderlyingEntry | undefined) {
  if (entry === undefined) {
    return null
  }
  return entry.kind === 'stock' ? 'stocks' : `index:${entry.name}`
}

function dayText({ date, in_store: stored, axis_trusted: trusted }: MarketDay) {
  if (!trusted) {
    return `${date} (axis untrusted, left out)`
  }
  return stored ? date : `${date} (not stored yet, slower)`
}

function Group({ label, entries }: { label: string; entries: readonly UnderlyingEntry[] | undefined }) {
  if (!entries || entries.length === 0) {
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

function listedFor(entry: UnderlyingEntry | undefined, days: readonly MarketDay[]) {
  const equity = entry?.kind === 'stock' ? entry.instruments.find((each) => each.instrument === 'equity') : undefined
  if (!equity) {
    return days
  }
  const from = equity.first_date ?? ''
  const to = equity.last_date ?? '9999-12-31'
  return days.filter((day) => day.date >= from && day.date <= to)
}

function newestFirst(days: MarketDay[]) {
  return days.toSorted((left, right) => right.date.localeCompare(left.date))
}

function watchingText({ date, underlying, attached, plan }: ReplaySession) {
  const strategy = attached === null ? 'without a strategy' : `with ${attached}`
  const brokerage = attached === null ? '' : `, ${plan === null ? 'excl. brokerage' : `brokerage by ${plan}`}`
  return `Watching ${date}, ${underlying}, ${strategy}${brokerage}`
}

export function DayBar({
  search,
  busy,
  session,
  note,
  onOpen,
}: {
  search: ReplaySearch
  busy: boolean
  session: ReplaySession | null
  note: string | null
  onOpen: (asked: OpenAsked) => void
}) {
  const catalogue = useUnderlyings()
  const [underlying, setUnderlying] = useState(search.underlying ?? session?.underlying ?? '')
  const [date, setDate] = useState(search.date ?? session?.date ?? '')
  const [open, setOpen] = useState(true)
  const form = useId()
  const offered = catalogue.data?.underlyings.filter(canReplay)
  const entry = offered?.find((each) => each.name === underlying)
  const stock = entry?.kind === 'stock'
  const days = useMarketDays(daysOf(entry))
  const choice = useStrategyChoice(search.run, underlying)
  const listed = newestFirst([...listedFor(entry, days.data?.days ?? [])])
  const usable = listed.some((day) => day.date === date && day.axis_trusted)
  const { strategy, name, ready } = choice.attachment
  const fromRun = search.run !== undefined
  const watched = session?.id ?? null
  useEffect(() => setOpen(watched === null), [watched])
  const submit = (event: FormEvent) => {
    event.preventDefault()
    if (entry) {
      const replay = { date, underlying, ...(strategy ? { strategy } : {}) }
      const plan = strategy?.brokerage_plan_id === undefined ? null : choice.covering.name
      onOpen({ replay, attached: name, plan })
    }
  }
  return (
    <div className={styles.dayBar}>
      {(session || note) && (
        <div className={styles.watching}>
          {session && <p className={styles.view}>{watchingText(session)}</p>}
          {note && (
            <p role="status" className={styles.note}>
              {note}
            </p>
          )}
          {session && (
            <button type="button" aria-expanded={open} aria-controls={form} onClick={() => setOpen(!open)}>
              {open ? 'Keep this day' : 'Change the day'}
            </button>
          )}
        </div>
      )}
      <form id={form} className={styles.form} aria-label="Open a day" hidden={!open} onSubmit={submit}>
        <div className={styles.dayRow}>
          <label>
            Underlying
            <select value={entry ? underlying : ''} onChange={(event) => setUnderlying(event.target.value)}>
              <option value="">choose one</option>
              <Group label="Indices, with their option chains" entries={offered?.filter(hasChain)} />
              <Group label="F&O stocks" entries={offered?.filter((each) => !hasChain(each))} />
            </select>
          </label>
          <label>
            Day
            <select value={date} onChange={(event) => setDate(event.target.value)}>
              <option value="">choose one</option>
              {listed.map((day) => (
                <option key={day.date} value={day.date} disabled={!day.axis_trusted}>
                  {dayText(day)}
                </option>
              ))}
            </select>
          </label>
          <StrategySelect choice={choice} fromRun={fromRun} underlying={underlying} />
          <button type="submit" data-variant="primary" disabled={!usable || !ready || busy}>
            Watch the day
          </button>
        </div>
        {offered && underlying !== '' && !entry && (
          <p role="status" className={styles.note}>
            {underlying} has no day of its own in the archive to replay.
          </p>
        )}
        {stock && <p className={styles.note}>A stock has no option chain: its spot and futures chart, and its option charts are greyed out.</p>}
        <StrategySettings choice={choice} fromRun={fromRun} underlying={underlying} date={date} />
        <Problems error={catalogue.error ?? days.error} />
      </form>
    </div>
  )
}
