import { keepPreviousData, useQuery } from '@tanstack/react-query'
import { getJson } from '../client'
import type { Payoff } from '../types/payoff'

export function payoffPath(id: string, ts: number, include: readonly number[] | null) {
  const legs = include === null ? '' : `&include=${include.join(',')}`
  return `/api/v1/replays/${id}/payoff?ts=${ts}${legs}`
}

export function usePayoff(id: string, ts: number, include: readonly number[] | null, book: string, enabled: boolean) {
  return useQuery({
    queryKey: ['replay', id, 'payoff', ts, include?.join(',') ?? 'all', book],
    queryFn: () => getJson<Payoff>(payoffPath(id, ts, include)),
    enabled,
    placeholderData: keepPreviousData,
    staleTime: Number.POSITIVE_INFINITY,
  })
}
