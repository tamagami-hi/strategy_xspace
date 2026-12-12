import { skipToken, useQuery } from '@tanstack/react-query'
import { getJson } from '../client'
import type { CandleDays, Chain, MarketDays } from '../types/market'

const MARKET_DAYS = '/api/v1/market/days'
const CANDLE_DAYS = '/api/v1/market/candle-days'
const NAMED = ':'

export function marketDaysKey(source: string | null) {
  return ['market', 'days', source] as const
}

function sourceParam(source: string) {
  const at = source.indexOf(NAMED)
  if (at < 0) {
    return encodeURIComponent(source)
  }
  return `${encodeURIComponent(source.slice(0, at))}${NAMED}${encodeURIComponent(source.slice(at + 1))}`
}

export function useMarketDays(source: string | null) {
  return useQuery({
    queryKey: marketDaysKey(source),
    queryFn: source === null ? skipToken : () => getJson<MarketDays>(`${MARKET_DAYS}?source=${sourceParam(source)}`),
  })
}

export function useCandleDays(source: string | null) {
  return useQuery({
    queryKey: ['market', 'candle-days', source],
    queryFn: source === null ? skipToken : () => getJson<CandleDays>(`${CANDLE_DAYS}?source=${sourceParam(source)}`),
  })
}

export function useIndexDays(underlying: string) {
  return useMarketDays(`index${NAMED}${underlying}`)
}

export function useIndexCandleDays(underlying: string) {
  return useCandleDays(`index${NAMED}${underlying}`)
}

export function useChain(underlying: string, date: string, time: string) {
  const name = encodeURIComponent(underlying)
  return useQuery({
    queryKey: ['market', 'chain', underlying, date, time],
    queryFn: () => getJson<Chain>(`/api/v1/market/chain?underlying=${name}&date=${date}&time=${time}`),
    enabled: date !== '' && time !== '',
  })
}
