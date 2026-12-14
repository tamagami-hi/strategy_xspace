import { type FormEvent, useState } from 'react'
import { useUnderlyings } from '../api/queries/strategies'
import type { NewReplay } from '../api/types/replay'
import { Problems } from '../pages/admin/Problems'
import styles from '../styles/replay.module.css'
import { CandleNote, DaySelect, NoChainNote, SourceSelect } from './DayChoice'
import { StrategySelect, StrategySettings } from './StrategyPicker'
import { UnderlyingOptions, canReplay } from './UnderlyingOptions'
import { useDayChoice } from './useDayChoice'
import type { OpenAsked, ReplaySession } from './useReplaySession'
import { type Attachment, useStrategyChoice } from './useStrategyChoice'

export interface ReplaySearch {
  date?: string
  underlying?: string
  run?: string
  source?: string
}

function asked(date: string, underlying: string, candles: boolean, { strategy }: Attachment, run?: string): NewReplay {
  const fromRun = strategy && run !== undefined ? { run_id: run } : {}
  return { date, underlying, ...(candles ? { source: 'candles' } : {}), ...(strategy ? { strategy } : {}), ...fromRun }
}

function barsText(source: ReplaySession['source'], bar: string | null | undefined) {
  return source === 'candles' ? `, on ${bar ? `${bar} ` : ''}minute bars` : ''
}

export function watchingText({ date, underlying, attached, plan, source, bar }: ReplaySession) {
  const strategy = attached === null ? 'without a strategy' : `with ${attached}${barsText(source, bar)}`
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
  const choice = useStrategyChoice(search.run, underlying, search.source)
  const run = choice.run.data
  const onMinutes = choice.runOnMinutes
  const reads = { candles: !fromRun || onMinutes, archive: !fromRun || (run !== undefined && !onMinutes) }
  const day = useDayChoice(entry, search.date ?? session?.date ?? '', reads.candles, reads.archive)
  const { date, source } = day
  const candles = source === 'candles'
  const attachment = choice.attachmentOn(candles)
  const { name, ready } = attachment
  const submit = (event: FormEvent) => {
    event.preventDefault()
    if (entry) {
      const plan = attachment.strategy?.brokerage_plan_id === undefined ? null : choice.covering.name
      onOpen({ replay: asked(date, underlying, candles, attachment, search.run), attached: name, plan })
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
              <UnderlyingOptions offered={offered} />
            </select>
          </label>
          <DaySelect choice={day} />
          <SourceSelect choice={day} />
          <StrategySelect choice={choice} fromRun={fromRun} underlying={underlying} />
          <button type="submit" data-variant="primary" disabled={source === null || !ready || busy}>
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
