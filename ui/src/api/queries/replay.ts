import { useQuery } from '@tanstack/react-query'
import { getJson } from '../client'
import type { Page } from '../types'
import type { Chain } from '../types/market'
import type { ReplaySeriesReply } from '../../replay/charts/daySeries'
import type { ReplaySession } from '../../replay/useReplaySession'
import type {
  Instrument,
  NewReplay,
  ReplayControl,
  ReplayMargin,
  ReplayOpened,
  ReplayState,
  RunToAttach,
  SeriesReply,
} from '../types/replay'
import { useSend } from './admin'
import { runKey } from './results'

const REPLAYS = '/api/v1/replays'
const MARKET = '/api/v1/market'
const INSTRUMENT_LIMIT = 20
const MIN_SEARCH_LETTERS = 2

export interface SeriesAsked {
  key: string
  date: string
  field: string
  fromTs: number
  toTs: number
}

export function replayStreamPath(id: string) {
  return `${REPLAYS}/${id}/stream`
}

export function useInstruments(underlying: string, search: string, date: string) {
  const text = search.trim()
  const named = underlying.trim().toUpperCase()
  return useQuery({
    queryKey: ['market', 'instruments', named, text, date],
    queryFn: () =>
      getJson<Page<Instrument>>(
        `${MARKET}/instruments?underlying=${encodeURIComponent(named)}&date=${date}&q=${encodeURIComponent(text)}&limit=${INSTRUMENT_LIMIT}`,
      ),
    enabled: text.length >= MIN_SEARCH_LETTERS && named !== '',
  })
}

export function useRunToAttach(run: string | undefined) {
  return useQuery({
    queryKey: runKey(run),
    queryFn: () => getJson<RunToAttach>(`/api/v1/runs/${run}`),
    enabled: run !== undefined,
  })
}

export function useOpenReplay() {
  return useSend<NewReplay, ReplayOpened>(
    'POST',
    () => REPLAYS,
    (replay) => replay,
    [],
  )
}

export function useCloseReplay() {
  return useSend<string, void>(
    'DELETE',
    (id) => `${REPLAYS}/${id}`,
    () => undefined,
    [],
  )
}

export function useReplayControl() {
  return useSend<{ id: string; control: ReplayControl }, { state: ReplayState }>(
    'POST',
    ({ id }) => `${REPLAYS}/${id}/control`,
    ({ control }) => control,
    [],
  )
}

export function readReplay(id: string) {
  return getJson<ReplayState>(`${REPLAYS}/${id}`)
}

export function readReplayChain(id: string, ts: number) {
  return getJson<Chain>(`${REPLAYS}/${id}/chain?ts=${ts}`)
}

export function readReplayMargin(id: string, ts: number) {
  return getJson<ReplayMargin>(`${REPLAYS}/${id}/margin?ts=${ts}`)
}

export function readReplaySeries(id: string, of: string, strike: number | null, expiry: string | null = null) {
  const at = strike === null ? '' : `&strike_paise=${strike}`
  const dated = expiry === null ? '' : `&expiry=${expiry}`
  return getJson<ReplaySeriesReply>(`${REPLAYS}/${id}/series?of=${of}${at}${dated}`)
}

export function readStraddleVwap(id: string, strike: number | null) {
  const of = strike === null ? 'of=atm_straddle_vwap' : `of=straddle_vwap&strike_paise=${strike}`
  return getJson<ReplaySeriesReply>(`${REPLAYS}/${id}/series?${of}`)
}

export function readSeries({ key, date, field, fromTs, toTs }: SeriesAsked) {
  return getJson<SeriesReply>(
    `${MARKET}/series?key=${encodeURIComponent(key)}&date=${date}&fields=${field}&from_ts=${fromTs}&to_ts=${toTs}`,
  )
}

const MOST_FUTURES = 12
const INDIA_VIX = 'INDIAVIX'

export type FuturesKind = 'FUT' | 'SFUT'

export function futuresKindOf({ chain }: Pick<ReplaySession, 'chain'>): FuturesKind {
  return chain === null ? 'SFUT' : 'FUT'
}

function securitiesOf(underlying: string, kind: FuturesKind | 'IDX', date: string) {
  const asked = `underlying=${encodeURIComponent(underlying)}&kind=${kind}&date=${date}&limit=${MOST_FUTURES}`
  return getJson<Page<Instrument>>(`${MARKET}/instruments?${asked}`)
}

export function useFutures(underlying: string, date: string, kind: FuturesKind, enabled = true) {
  return useQuery({
    queryKey: ['market', 'futures', underlying, date, kind],
    queryFn: async () => {
      const page = await securitiesOf(underlying, kind, date)
      return page.items.toSorted((left, right) => (left.expiry ?? '').localeCompare(right.expiry ?? ''))
    },
    enabled,
    staleTime: Number.POSITIVE_INFINITY,
  })
}

export async function readIndiaVix(date: string): Promise<Instrument | null> {
  const page = await securitiesOf(INDIA_VIX, 'IDX', date)
  return page.items.at(0) ?? null
}
