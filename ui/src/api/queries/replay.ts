import { useQuery } from '@tanstack/react-query'
import { getJson } from '../client'
import type { Page } from '../types'
import type { Chain } from '../types/market'
import type { ReplaySeriesReply } from '../../replay/charts/daySeries'
import type {
  Instrument,
  MarketDays,
  NewReplay,
  ReplayControl,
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
  security: number
  date: string
  field: string
  fromTs: number
  toTs: number
}

export function replayStreamPath(id: string) {
  return `${REPLAYS}/${id}/stream`
}

export function useMarketDays(source: string | null) {
  return useQuery({
    queryKey: ['market', 'days', source],
    queryFn: () => getJson<MarketDays>(`${MARKET}/days?source=${source}`),
    enabled: source !== null,
  })
}

export function useInstruments(search: string, date: string) {
  const text = search.trim()
  return useQuery({
    queryKey: ['market', 'instruments', text, date],
    queryFn: () =>
      getJson<Page<Instrument>>(
        `${MARKET}/instruments?q=${encodeURIComponent(text)}&date=${date}&limit=${INSTRUMENT_LIMIT}`,
      ),
    enabled: text.length >= MIN_SEARCH_LETTERS,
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

export function readReplaySeries(id: string, of: string, strike: number | null) {
  const at = strike === null ? '' : `&strike_paise=${strike}`
  return getJson<ReplaySeriesReply>(`${REPLAYS}/${id}/series?of=${of}${at}`)
}

export function readStraddleVwap(id: string, kind: 'straddle' | 'atm_straddle', strike: number | null, width: number) {
  const at = strike === null ? '' : `&strike_paise=${strike}`
  return getJson<ReplaySeriesReply>(`${REPLAYS}/${id}/series?of=${kind}_vwap${at}&width_seconds=${width}`)
}

export function readSeries({ security, date, field, fromTs, toTs }: SeriesAsked) {
  return getJson<SeriesReply>(
    `${MARKET}/series?security_id=${security}&date=${date}&fields=${field}&from_ts=${fromTs}&to_ts=${toTs}`,
  )
}

const MOST_FUTURES = 12
const INDIA_VIX = 'INDIAVIX'

function securitiesOf(underlying: string, kind: 'FUT' | 'IDX', date: string) {
  const asked = `underlying=${encodeURIComponent(underlying)}&kind=${kind}&date=${date}&limit=${MOST_FUTURES}`
  return getJson<Page<Instrument>>(`${MARKET}/instruments?${asked}`)
}

export function useFutures(underlying: string, date: string) {
  return useQuery({
    queryKey: ['market', 'futures', underlying, date],
    queryFn: async () => {
      const page = await securitiesOf(underlying, 'FUT', date)
      return page.items.toSorted((left, right) => (left.expiry ?? '').localeCompare(right.expiry ?? ''))
    },
    staleTime: Number.POSITIVE_INFINITY,
  })
}

export async function readIndiaVix(date: string): Promise<Instrument | null> {
  const page = await securitiesOf(INDIA_VIX, 'IDX', date)
  return page.items.at(0) ?? null
}

export function instrumentQuery(id: number | null) {
  return {
    queryKey: ['market', 'instrument', id],
    queryFn: () => getJson<Instrument>(`${MARKET}/instruments/${id}`),
    enabled: id !== null,
    staleTime: Number.POSITIVE_INFINITY,
  }
}

export function useInstrument(id: number | null) {
  return useQuery(instrumentQuery(id))
}
