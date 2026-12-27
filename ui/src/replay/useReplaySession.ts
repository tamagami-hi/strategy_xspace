import { useQueryClient } from '@tanstack/react-query'
import { useState } from 'react'
import { ApiError } from '../api/client'
import { useCloseReplay, useOpenReplay } from '../api/queries/replay'
import { marketStatusKey } from '../api/queries/session'
import type { CandleFiles, CandleFuture, DaySource, LiveOpened, NewReplay, ReplayChain, ReplayGrid, RunDay } from '../api/types/replay'
import type { BegunWhatIf } from '../whatif/begun'
import { replayStore, useKeptReplay } from './replayStore'

export interface OpenAsked {
  replay: NewReplay
  attached: string | null
  plan: string | null
}

export interface ReplaySession {
  id: string
  grid: ReplayGrid
  chain: ReplayChain | null
  date: string
  underlying: string
  attached: string | null
  plan: string | null
  source?: DaySource
  bar?: string | null
  noChain?: string | null
  noSpot?: string | null
  candleFutures?: readonly CandleFuture[]
  noFutures?: string | null
  sharePrices?: string | null
  whatIf?: BegunWhatIf
  live?: LiveOpened
}

const NOT_FOUND = 404

function candleParts(candles: CandleFiles | undefined) {
  return {
    noChain: candles?.no_chain ?? null,
    noSpot: candles?.no_spot ?? null,
    candleFutures: candles?.futures ?? [],
    noFutures: candles?.no_futures ?? null,
    sharePrices: candles?.share_prices ?? null,
  }
}
const ELSEWHERE = 'An older replay of yours was closed first.'

function notInRun(date: string, runDay: RunDay | undefined) {
  return runDay?.held === false ? `The run holds no day on ${date}, so it opened as the picker opens a day without a run.` : null
}

function goneAlready(error: unknown) {
  if (!(error instanceof ApiError && error.status === NOT_FOUND)) {
    throw error
  }
}

function goesOn({ date, underlying, source }: NewReplay) {
  const older = replayStore.kept()?.session
  return source === 'live' && older?.live?.snapshot === false && older.date === date && older.underlying === underlying
}

export function isMarketOpen(error: Error | null) {
  return error instanceof ApiError && error.code === 'market_open'
}

export function useReplaySession() {
  const opening = useOpenReplay()
  const closing = useCloseReplay()
  const client = useQueryClient()
  const { replay, note, opening: elsewhere } = useKeptReplay()
  const [problem, setProblem] = useState<Error | null>(null)
  const { mutateAsync: closeFirst } = closing

  const closeOlder = async () => {
    const older = replayStore.drop()
    if (older === null) {
      return null
    }
    await closeFirst(older.id).catch(goneAlready)
    const said = `The earlier replay of ${older.date}, ${older.underlying}, was closed first.`
    replayStore.say(said)
    return said
  }

  const open = async ({ replay: asked, attached, plan }: OpenAsked) => {
    if (replayStore.opening()) {
      return
    }
    setProblem(null)
    replayStore.open(true)
    try {
      const said = goesOn(asked) ? null : await closeOlder()
      const opened = await opening.mutateAsync(asked)
      const { date, underlying } = asked
      const kept = { id: opened.replay_id, grid: opened.grid, chain: opened.chain, date, underlying, attached, plan }
      const bar = asked.strategy?.bar_timeframe ?? null
      const candles = opened.source === 'candles' ? { source: opened.source, bar, ...candleParts(opened.candles) } : {}
      const session = { ...kept, ...candles, ...(opened.live === undefined ? {} : { live: opened.live }) }
      replayStore.hold(session, notInRun(date, opened.run_day) ?? (opened.closed_replay_id ? ELSEWHERE : said))
    } catch (error) {
      setProblem(error as Error)
      if (isMarketOpen(error as Error)) {
        await client.invalidateQueries({ queryKey: marketStatusKey })
      }
    } finally {
      replayStore.open(false)
    }
  }

  const session = replay?.session ?? null
  const isLive = session?.live !== undefined
  return { session: isLive ? null : session, live: isLive ? session : null, note, problem, open, busy: elsewhere || opening.isPending || closing.isPending }
}
