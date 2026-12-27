import { useQuery } from '@tanstack/react-query'
import { getJson } from '../client'
import type { LiveStatus } from '../types/live'

const WHILE_SHOWN_MS = 5_000
const OTHERWISE_MS = 30_000

export function useLiveStatus(isShown: boolean) {
  return useQuery({
    queryKey: ['live', 'status'],
    queryFn: () => getJson<LiveStatus>('/api/v1/live/status'),
    refetchInterval: isShown ? WHILE_SHOWN_MS : OTHERWISE_MS,
  })
}
