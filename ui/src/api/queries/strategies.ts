import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query'
import { ApiError, getJson, sendJson } from '../client'
import type { Catalogue, Page, Validated } from '../types'
import type { Holdout, HoldoutSpend, StoredVersion, StrategyFull, StrategyRow } from '../types/strategies'
import { useMe, useSend, useToken } from './admin'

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

export function useStrategies(archived = false, enabled = true) {
  return useQuery({
    enabled,
    queryKey: [...strategiesKey, 'list', archived],
    queryFn: () => getJson<Page<StrategyRow>>(`/api/v1/strategies?${archived ? 'archived=true&' : ''}limit=500`),
  })
}

export type StrategyAccess = 'owner' | 'admin' | 'checking'

export function useStrategyAccess(id: string, owner: string | null = null): StrategyAccess {
  const me = useMe()
  const admin = me.data?.user.role === 'admin'
  const own = useStrategies(true, admin && owner === null)
  if (!me.data) {
    return 'checking'
  }
  if (!admin) {
    return 'owner'
  }
  if (owner !== null) {
    return owner === me.data.user.username ? 'owner' : 'admin'
  }
  if (own.isError) {
    return 'admin'
  }
  if (!own.data) {
    return 'checking'
  }
  return own.data.items.some((row) => row.id === id) ? 'owner' : 'admin'
}

export function useStrategyDetail(id: string) {
  return useQuery({
    queryKey: [...strategiesKey, id],
    queryFn: () => getJson<StrategyFull>(`/api/v1/strategies/${id}`),
  })
}

export function useStoredVersion(id: string, version: number | undefined) {
  return useQuery({
    queryKey: [...strategiesKey, id, 'versions', version],
    queryFn: () => getJson<StoredVersion>(`/api/v1/strategies/${id}/versions/${version}`),
    enabled: version !== undefined,
  })
}

export function useValidate() {
  const token = useToken()
  return useMutation({
    mutationFn: async (spec: unknown) =>
      sendJson<Validated>('POST', '/api/v1/strategies/validate', await token(), { spec }),
  })
}

export function useCreateStrategy() {
  const token = useToken()
  const client = useQueryClient()
  return useMutation({
    mutationFn: async (strategy: NewStrategy) =>
      sendJson<{ id: string; version: number }>('POST', '/api/v1/strategies', await token(), strategy),
    onSuccess: () => client.invalidateQueries({ queryKey: strategiesKey }),
  })
}

export function useAddVersion(id: string) {
  return useSend<unknown, { version: number }>('POST', () => `/api/v1/strategies/${id}/versions`, (spec) => ({ spec }), [strategiesKey])
}

export function useChangeStrategy(id: string) {
  return useSend<{ archived: boolean }, StrategyFull>('PATCH', () => `/api/v1/strategies/${id}`, (change) => change, [strategiesKey])
}

export function useDeleteStrategy(id: string) {
  return useSend<void, void>('DELETE', () => `/api/v1/strategies/${id}`, () => undefined, [])
}

export function useGiveCopy(id: string) {
  return useSend<{ grantee_username: string; version: number }, { strategy_id: string; version: number }>(
    'POST',
    () => `/api/v1/strategies/${id}/copy`,
    (copy) => copy,
    [],
  )
}

function holdoutKey(id: string) {
  return [...strategiesKey, id, 'holdout']
}

async function holdoutOf(id: string) {
  try {
    return await getJson<Holdout>(`/api/v1/strategies/${id}/holdout`)
  } catch (error) {
    if (error instanceof ApiError && error.status === 404) {
      return null
    }
    throw error
  }
}

export function useHoldout(id: string) {
  return useQuery({ queryKey: holdoutKey(id), queryFn: () => holdoutOf(id) })
}

export function useLockHoldout(id: string) {
  return useSend<{ from_date: string; to_date: string }, Holdout>('POST', () => `/api/v1/strategies/${id}/holdout`, (dates) => dates, [
    holdoutKey(id),
  ])
}

export function useSpendHoldout(id: string, holdout: string) {
  return useSend<HoldoutSpend, { run_id: string; job_id: string }>('POST', () => `/api/v1/holdouts/${holdout}/spend`, (run) => run, [
    holdoutKey(id),
  ])
}
