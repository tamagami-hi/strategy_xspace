import { useEffect, useMemo, useState } from 'react'
import { futuresKindOf, useFutures } from '../../api/queries/replay'
import type { Instrument, ReplayFill, ReplayState } from '../../api/types/replay'
import type { Mark } from '../../charts/fillMarks'
import { formatRupees } from '../../format/rupees'
import { istSeconds } from '../../format/time'
import { reasonName } from '../../format/reasons'
import styles from '../../styles/replayCharts.module.css'
import type { LevelBook } from '../levelBook'
import { replayStore, useKeptReplay } from '../replayStore'
import type { InstrumentsOf } from '../instrumentsOf'
import type { ReplaySession } from '../useReplaySession'
import { ChartPane } from './ChartPane'
import { PaneGuard } from './PaneGuard'
import { ALL_LAYERS, type LayoutName, type PaneLook, type Remembered, lookAt, panesOf } from './layouts'
import type { AverageLine } from './paneChart'
import { conditionCharts, paneLevelsOf } from './paneLevels'
import { bookSides, sideBook } from './sideBook'
import type { LegChoice } from './SourcePicker'
import { type ChartSource, holds, isBookSource, isOneSecurity, legSource, nearestStrike } from './source'

const PAISE_PER_RUPEE = 100
const SIDES = { buy: 'bought', sell: 'sold' } as const

function withLook(looks: readonly PaneLook[], at: number, next: PaneLook) {
  const held = Array.from({ length: Math.max(looks.length, at + 1) }, (_, each) => lookAt(looks, each))
  return held.map((look, each) => (each === at ? next : look))
}

function isCompact(layout: LayoutName, at: number) {
  return layout === 'columns' || layout === 'four' || (layout === 'three' && at > 0)
}

const NO_STRIKES: readonly number[] = []
const NO_AVERAGES: AverageLine[] = []
const NOTHING_CHOSEN: Readonly<Record<number, ChartSource>> = {}
const NO_FUTURES: readonly Instrument[] = []

function firstSources(
  chained: boolean,
  strikes: readonly number[],
  spot: number | null,
  futures: readonly Instrument[],
  spotOnly: boolean,
): ChartSource[] {
  const ahead: ChartSource[] = futures.map((security) => ({ kind: 'future', security }))
  if (spotOnly) {
    return [{ kind: 'spot' }, { kind: 'vix' }]
  }
  if (!chained) {
    return [{ kind: 'spot' }, ...ahead]
  }
  const strike = spot === null ? null : nearestStrike(strikes, spot)
  const atStrike: ChartSource[] = strike === null ? [] : [{ kind: 'ce', strike }, { kind: 'pe', strike }]
  return [{ kind: 'spot' }, { kind: 'atm_straddle' }, ...atStrike, ...ahead]
}

function marksOf(source: ChartSource, fills: readonly ReplayFill[], instruments: InstrumentsOf): Mark[] {
  return fills.flatMap(({ ts, side, leg, qty, price_paise: price, reason, key: id }) => {
    const instrument = instruments.get(id)
    const on = source.kind === 'spot' || source.kind === 'vix' || (instrument ? holds(source, instrument) : false)
    return on
      ? [{ ts, side, text: `${istSeconds(ts)} ${SIDES[side]} ${qty} at ${formatRupees(price)}, leg ${leg + 1}, ${reasonName(reason)}` }]
      : []
  })
}

function averagesOf(source: ChartSource, state: ReplayState | null, instruments: InstrumentsOf): AverageLine[] {
  if (!isOneSecurity(source)) {
    return []
  }
  return (state?.positions ?? []).flatMap(({ key: id, leg, qty, avg_paise: average }) => {
    const instrument = instruments.get(id)
    return instrument && holds(source, instrument) && average !== null
      ? [{ price: average / PAISE_PER_RUPEE, title: `leg ${leg + 1} ${qty < 0 ? 'sold' : 'bought'}`, sold: qty < 0 }]
      : []
  })
}

function legsOf(state: ReplayState | null, instruments: InstrumentsOf): LegChoice[] {
  const rows = [...(state?.positions ?? []), ...(state?.closed ?? [])]
  const seen = new Map(rows.toReversed().map(({ leg, key: id, qty }) => [`${leg} ${id}`, { leg, id, sold: qty < 0 }] as const))
  return [...seen.values()]
    .flatMap(({ leg, id, sold }) => {
      const instrument = instruments.get(id)
      return instrument ? [{ leg, instrument, sold }] : []
    })
    .toSorted((left, right) => left.leg - right.leg)
}

function useSources(session: ReplaySession, spot: number | null, futures: readonly Instrument[] | undefined) {
  const kept = useKeptReplay().replay
  const mine = kept?.session.id === session.id ? kept : null
  const chosen = mine?.sources ?? NOTHING_CHOSEN
  const taken = mine?.first ?? null
  const chained = session.chain !== null
  const strikes = session.chain?.strikes ?? NO_STRIKES
  const known = futures ?? NO_FUTURES
  const spotOnly = typeof session.noChain === 'string'
  const [first, setFirst] = useState<readonly ChartSource[]>(() => taken ?? firstSources(chained, strikes, spot, known, spotOnly))
  const settles = taken === null && spot !== null && futures !== undefined
  useEffect(() => {
    if (settles) {
      const settled = firstSources(chained, strikes, spot, known, spotOnly)
      setFirst(settled)
      replayStore.takeFirst(session.id, settled)
    }
  }, [settles])
  return {
    at: (at: number) => chosen[at] ?? first[at] ?? first[0],
    choose: (at: number, source: ChartSource) => replayStore.choose(session.id, at, source),
  }
}

export function ChartGrid({
  session,
  state,
  fills,
  levels,
  instruments,
  layout,
  looks,
  shown,
  onLooks,
}: {
  session: ReplaySession
  state: ReplayState | null
  fills: readonly ReplayFill[]
  levels: LevelBook
  instruments: InstrumentsOf
  layout: LayoutName
  looks: Remembered['looks']
  shown: { key: string; asked: number } | null
  onLooks: (looks: PaneLook[]) => void
}) {
  const position = state?.ts ?? session.grid.first_ts
  const spot = state?.spot_paise ?? null
  const candles = session.source === 'candles'
  const futuresRead = useFutures(session.underlying, session.date, futuresKindOf(session), !candles)
  const futures = futuresRead.isError || candles ? NO_FUTURES : futuresRead.data
  const sources = useSources(session, spot, futures)
  const legs = useMemo(() => legsOf(state, instruments), [state?.positions, state?.closed, instruments])
  useEffect(() => {
    const instrument = shown === null ? undefined : instruments.get(shown.key)
    if (instrument) {
      sources.choose(panesOf(layout) - 1, legSource(instrument) ?? { kind: 'security', security: instrument })
    }
  }, [shown?.asked])
  const panes = Array.from({ length: panesOf(layout) }, (_, at) => sources.at(at))
  return (
    <div className={styles.grid} data-layout={layout}>
      {panes.map((source, at) => (
        <Pane
          key={at}
          at={at}
          compact={isCompact(layout, at)}
          source={source}
          {...{ session, state, fills, levels, instruments, position, spot, legs }}
          futures={futures ?? NO_FUTURES}
          look={lookAt(looks, at)}
          onSource={(next) => sources.choose(at, next)}
          onLook={(next) => onLooks(withLook(looks, at, next))}
        />
      ))}
    </div>
  )
}

function Pane({
  at,
  compact,
  source,
  session,
  state,
  fills,
  levels,
  instruments,
  position,
  spot,
  legs,
  futures,
  look,
  onSource,
  onLook,
}: {
  at: number
  compact: boolean
  source: ChartSource
  session: ReplaySession
  state: ReplayState | null
  fills: readonly ReplayFill[]
  levels: LevelBook
  instruments: InstrumentsOf
  position: number
  spot: number | null
  legs: readonly LegChoice[]
  futures: readonly Instrument[]
  look: PaneLook
  onSource: (source: ChartSource) => void
  onLook: (look: PaneLook) => void
}) {
  const marks = useMemo(() => marksOf(source, fills, instruments), [source, fills, instruments])
  const book = useMemo(() => (isBookSource(source) ? sideBook(levels, source.side) : levels), [source, levels])
  const drawn = useMemo(
    () => paneLevelsOf(source, fills, book, position, instruments, futures),
    [source, fills, book, position, instruments, futures],
  )
  const conditions = useMemo(() => conditionCharts(levels), [levels.defs])
  const books = useMemo(() => bookSides(levels), [levels.defs, levels.steps])
  const boxed = (look.layers ?? ALL_LAYERS).boxes && drawn.boxes.length > 0
  const lines = boxed ? NO_AVERAGES : averagesOf(source, state, instruments)
  const averages = useMemo(() => lines, [JSON.stringify(lines)])
  return (
    <PaneGuard name={String(at + 1)} reset={JSON.stringify([source, look])}>
      <ChartPane
        name={String(at + 1)}
        compact={compact}
        session={session}
        source={source}
        look={look}
        position={position}
        spot={spot}
        strikes={session.chain?.strikes ?? NO_STRIKES}
        futures={futures}
        legs={legs}
        marks={marks}
        averages={averages}
        book={book}
        levels={drawn}
        conditions={conditions}
        books={books}
        strategy={session.attached !== null}
        onSource={onSource}
        onLook={onLook}
      />
    </PaneGuard>
  )
}
