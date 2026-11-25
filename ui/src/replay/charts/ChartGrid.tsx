import { useEffect, useMemo, useState } from 'react'
import type { ReplayFill, ReplayState } from '../../api/types/replay'
import type { Mark } from '../../charts/fillMarks'
import { formatRupees } from '../../format/rupees'
import { istSeconds } from '../../format/time'
import { reasonName } from '../../format/reasons'
import styles from '../../styles/replayCharts.module.css'
import type { InstrumentsOf } from '../useInstrumentsOf'
import type { ReplaySession } from '../useReplaySession'
import { ChartPane } from './ChartPane'
import { createCrossed } from './crossed'
import { type LayoutName, MOST_PANES, type PaneLook, type Remembered, lookAt, panesOf } from './layouts'
import type { AverageLine } from './paneChart'
import type { LegChoice } from './SourcePicker'
import { type ChartSource, holds, isOneSecurity, legSource, nearestStrike } from './source'

const PAISE_PER_RUPEE = 100
const SIDES = { buy: 'bought', sell: 'sold' } as const

function withLook(looks: readonly PaneLook[], at: number, next: PaneLook) {
  const held = Array.from({ length: Math.max(looks.length, at + 1) }, (_, each) => lookAt(looks, each))
  return held.map((look, each) => (each === at ? next : look))
}

function isCompact(layout: LayoutName, at: number) {
  return layout === 'columns' || layout === 'four' || (layout === 'three' && at > 0)
}

function firstSources(strikes: readonly number[], spot: number | null): ChartSource[] {
  const strike = spot === null ? null : nearestStrike(strikes, spot)
  const atStrike: ChartSource[] = strike === null ? [] : [{ kind: 'ce', strike }, { kind: 'pe', strike }]
  return [{ kind: 'spot' }, { kind: 'atm_straddle' }, ...atStrike]
}

function marksOf(source: ChartSource, fills: readonly ReplayFill[], instruments: InstrumentsOf): Mark[] {
  return fills.flatMap(({ ts, side, leg, qty, price_paise: price, reason, security_id: id }) => {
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
  return (state?.positions ?? []).flatMap(({ security_id: id, leg, qty, avg_paise: average }) => {
    const instrument = instruments.get(id)
    return instrument && holds(source, instrument) && average !== null
      ? [{ price: average / PAISE_PER_RUPEE, title: `leg ${leg + 1} ${qty < 0 ? 'sold' : 'bought'}`, sold: qty < 0 }]
      : []
  })
}

function legsOf(state: ReplayState | null, instruments: InstrumentsOf): LegChoice[] {
  const rows = [...(state?.positions ?? []), ...(state?.closed ?? [])]
  const seen = new Map(rows.map(({ leg, security_id: id }) => [`${leg} ${id}`, { leg, id }] as const))
  return [...seen.values()]
    .flatMap(({ leg, id }) => {
      const instrument = instruments.get(id)
      return instrument ? [{ leg, instrument }] : []
    })
    .toSorted((left, right) => left.leg - right.leg)
}

function useSources(session: ReplaySession, spot: number | null) {
  const [chosen, setChosen] = useState<Record<number, ChartSource>>({})
  const strikes = session.chain.strikes
  const [first, setFirst] = useState<ChartSource[]>(() => firstSources(strikes, spot))
  const waits = first.length < MOST_PANES && spot !== null
  useEffect(() => {
    if (waits) {
      setFirst(firstSources(strikes, spot))
    }
  }, [waits])
  return {
    at: (at: number) => chosen[at] ?? first[at] ?? first[0],
    choose: (at: number, source: ChartSource) => setChosen((held) => ({ ...held, [at]: source })),
  }
}

export function ChartGrid({
  session,
  state,
  fills,
  instruments,
  layout,
  looks,
  shown,
  onLooks,
}: {
  session: ReplaySession
  state: ReplayState | null
  fills: readonly ReplayFill[]
  instruments: InstrumentsOf
  layout: LayoutName
  looks: Remembered['looks']
  shown: { security: number; asked: number } | null
  onLooks: (looks: PaneLook[]) => void
}) {
  const crossed = useMemo(createCrossed, [])
  const position = state?.ts ?? session.grid.first_ts
  const spot = state?.spot_paise ?? null
  const sources = useSources(session, spot)
  const legs = useMemo(() => legsOf(state, instruments), [state?.positions, state?.closed, instruments])
  useEffect(() => {
    const instrument = shown === null ? undefined : instruments.get(shown.security)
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
          {...{ session, state, fills, instruments, position, spot, legs, crossed }}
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
  instruments,
  position,
  spot,
  legs,
  crossed,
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
  instruments: InstrumentsOf
  position: number
  spot: number | null
  legs: readonly LegChoice[]
  crossed: ReturnType<typeof createCrossed>
  look: PaneLook
  onSource: (source: ChartSource) => void
  onLook: (look: PaneLook) => void
}) {
  const marks = useMemo(() => marksOf(source, fills, instruments), [source, fills, instruments])
  const lines = averagesOf(source, state, instruments)
  const averages = useMemo(() => lines, [JSON.stringify(lines)])
  return (
    <ChartPane
      name={String(at + 1)}
      compact={compact}
      session={session}
      source={source}
      look={look}
      position={position}
      spot={spot}
      strikes={session.chain.strikes}
      legs={legs}
      marks={marks}
      averages={averages}
      crossed={crossed}
      onSource={onSource}
      onLook={onLook}
    />
  )
}
