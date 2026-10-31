import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query'
import { getJson, sendJson } from '../client'
import type { Catalogue, Page, StrategySummary, Validated } from '../types'
import { useMe } from './admin'

export const strategiesKey = ['strategies']

export interface Range {
  from: string
  to: string
}

export interface NewStrategy {
  name: string
  description: string
  spec: unknown
}

export function useUnderlyings(range?: Range) {
  const query = range ? `?from=${range.from}&to=${range.to}` : ''
  return useQuery({
    queryKey: ['market', 'underlyings', range?.from ?? null, range?.to ?? null],
    queryFn: () => getJson<Catalogue>(`/api/v1/market/underlyings${query}`),
  })
}

export function useStrategies() {
  return useQuery({
    queryKey: strategiesKey,
    queryFn: () => getJson<Page<StrategySummary>>('/api/v1/strategies?limit=500'),
  })
}

export function useValidate() {
  const me = useMe()
  return useMutation({
    mutationFn: (spec: unknown) =>
      sendJson<Validated>('POST', '/api/v1/strategies/validate', me.data?.csrf_token ?? '', { spec }),
  })
}

export function useCreateStrategy() {
  const me = useMe()
  const client = useQueryClient()
  return useMutation({
    mutationFn: (strategy: NewStrategy) =>
      sendJson<{ id: string; version: number }>('POST', '/api/v1/strategies', me.data?.csrf_token ?? '', strategy),
    onSuccess: () => client.invalidateQueries({ queryKey: strategiesKey }),
  })
}
