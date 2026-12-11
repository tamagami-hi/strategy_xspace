import { type FormEvent, useState } from 'react'
import { hasOptionChain } from '../api/catalogue'
import { useUnderlyings } from '../api/queries/strategies'
import type { UnderlyingEntry } from '../api/types'
import type { NewReplay } from '../api/types/replay'
import { Problems } from '../pages/admin/Problems'
import styles from '../styles/replay.module.css'
import { CandleNote, DaySelect, NoChainNote, SourceSelect } from './DayChoice'
import { StrategySelect, StrategySettings } from './StrategyPicker'
import { useDayChoice } from './useDayChoice'
import type { OpenAsked, ReplaySession } from './useReplaySession'
import { type Attachment, useStrategyChoice } from './useStrategyChoice'

export interface ReplaySearch {
  date?: string
  underlying?: string
  run?: string
}

export function canReplay(entry: UnderlyingEntry) {
  return hasOptionChain(entry) || (entry.kind === 'stock' && entry.instruments.some((each) => each.instrument === 'equity'))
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

function asked(date: string, underlying: string, candles: boolean, { strategy }: Attachment): NewReplay {
  if (candles) {
    return { date, underlying, source: 'candles' }
  }
  return { date, underlying, ...(strategy ? { strategy } : {}) }
}

export function watchingText({ date, underlying, attached, plan, source }: ReplaySession) {
  const strategy = attached === null ? 'without a strategy' : `with ${attached}`
  const brokerage = attached === null ? '' : `, ${plan === null ? 'excl. brokerage' : `brokerage by ${plan}`}`
  const candles = source === 'candles' ? 'minute candles, ' : ''
  return `Watching ${date}, ${underlying}, ${candles}${strategy}${brokerage}`
}

export function DayBar({
  search,
  busy,
  session,
  note,
  open,
  form,
  onOpen,
}: {
  search: ReplaySearch
  busy: boolean
  session: ReplaySession | null
  note: string | null
  open: boolean
  form: string
  onOpen: (asked: OpenAsked) => void
}) {
  const catalogue = useUnderlyings()
  const [underlying, setUnderlying] = useState(search.underlying ?? session?.underlying ?? '')
  const offered = catalogue.data?.underlyings.filter(canReplay)
  const entry = offered?.find((each) => each.name === underlying)
  const stock = entry?.kind === 'stock'
  const fromRun = search.run !== undefined
  const day = useDayChoice(entry, search.date ?? session?.date ?? '', !fromRun)
  const { date, source } = day
  const candles = source === 'candles'
  const choice = useStrategyChoice(search.run, underlying)
  const { name, ready } = choice.attachment
  const submit = (event: FormEvent) => {
    event.preventDefault()
    if (entry) {
      const plan = candles || choice.attachment.strategy?.brokerage_plan_id === undefined ? null : choice.covering.name
      onOpen({ replay: asked(date, underlying, candles, choice.attachment), attached: candles ? null : name, plan })
    }
  }
  return (
    <div className={styles.dayBar} hidden={!open && note === null}>
      {note && (
        <p role="status" className={styles.dayNote}>
          {note}
        </p>
      )}
      <form id={form} className={styles.form} aria-label="Open a day" hidden={!open} onSubmit={submit}>
        <div className={styles.dayRow} data-sources={day.sources.length}>
          <label>
            Underlying
            <select value={entry ? underlying : ''} onChange={(event) => setUnderlying(event.target.value)}>
              <option value="">choose one</option>
              <Group label="Indices, with their option chains" entries={offered?.filter(hasOptionChain)} />
              <Group label="F&O stocks" entries={offered?.filter((each) => !hasOptionChain(each))} />
            </select>
          </label>
          <DaySelect choice={day} />
          <SourceSelect choice={day} />
          <StrategySelect choice={choice} fromRun={fromRun} underlying={underlying} candles={candles} />
          <button type="submit" data-variant="primary" disabled={source === null || (!candles && !ready) || busy}>
            Watch the day
          </button>
        </div>
        {offered && underlying !== '' && !entry && (
          <p role="status" className={styles.note}>
            {underlying} has no day of its own in the archive to replay.
          </p>
        )}
        {stock && <p className={styles.note}>A stock has no option chain: its spot and futures chart, and its option charts are greyed out.</p>}
        <NoChainNote choice={day} />
        <CandleNote choice={day} />
        <StrategySettings choice={choice} fromRun={fromRun} underlying={underlying} date={date} candles={candles} />
        <Problems error={catalogue.error ?? day.problem} />
      </form>
    </div>
  )
}
