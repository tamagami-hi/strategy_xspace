import { type QueryClient, QueryObserver, type QueryObserverResult, queryOptions, useQuery } from '@tanstack/react-query'
import { getJson } from '../client'
import type { LiveChain, LiveStatus } from '../types/live'

const WHILE_SHOWN_MS = 5_000
const OTHERWISE_MS = 30_000
const EVERY_SECOND_MS = 1_000
const QUIET_AFTER_MS = 60_000
const WHILE_QUIET_MS = 10_000

export function useLiveStatus(isShown: boolean) {
  return useQuery({
    queryKey: ['live', 'status'],
    queryFn: () => getJson<LiveStatus>('/api/v1/live/status'),
    refetchInterval: isShown ? WHILE_SHOWN_MS : OTHERWISE_MS,
  })
}

function isQuiet(chain: LiveChain | undefined) {
  return chain !== undefined && (chain.ts === null || chain.now_ts - chain.ts > QUIET_AFTER_MS)
}

function liveChainOf(underlying: string) {
  return queryOptions({
    queryKey: ['live', 'chain', underlying],
    queryFn: () => getJson<LiveChain>(`/api/v1/live/chain?underlying=${encodeURIComponent(underlying)}`),
    refetchInterval: ({ state }) => (isQuiet(state.data) ? WHILE_QUIET_MS : EVERY_SECOND_MS),
  })
}

export function useLiveChain(underlying: string, isShown: boolean) {
  return useQuery({ ...liveChainOf(underlying), enabled: isShown })
}

export function watchLiveChain(client: QueryClient, underlying: string, onChain: (chain: LiveChain | null) => void) {
  let told: LiveChain | null = null
  return new QueryObserver(client, liveChainOf(underlying)).subscribe(({ data, dataUpdatedAt }: QueryObserverResult<LiveChain>) => {
    const chain = data !== undefined && Date.now() - dataUpdatedAt <= QUIET_AFTER_MS ? data : null
    if (chain !== told) {
      told = chain
      onChain(chain)
    }
  })
}
