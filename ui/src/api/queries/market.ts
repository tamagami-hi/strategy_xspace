import { useQuery } from '@tanstack/react-query'
import { getJson } from '../client'
import type { Chain, MarketDays } from '../types/market'

export function useIndexDays(underlying: string) {
  const source = `index:${encodeURIComponent(underlying)}`
  return useQuery({
    queryKey: ['market', 'days', source],
    queryFn: () => getJson<MarketDays>(`/api/v1/market/days?source=${source}`),
  })
}

export function useChain(underlying: string, date: string, time: string) {
  const name = encodeURIComponent(underlying)
  return useQuery({
    queryKey: ['market', 'chain', underlying, date, time],
    queryFn: () => getJson<Chain>(`/api/v1/market/chain?underlying=${name}&date=${date}&time=${time}`),
    enabled: date !== '' && time !== '',
  })
}
