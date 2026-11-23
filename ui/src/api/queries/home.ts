import { useQuery } from '@tanstack/react-query'
import { getJson } from '../client'
import type { Health, Items } from '../types'
import type { MarketOverview, UsageRow } from '../types/admin'
import { marketKey, usageKey } from './admin'

export function useAdminMarket(admin: boolean) {
  return useQuery({
    queryKey: marketKey,
    queryFn: () => getJson<MarketOverview>('/api/v1/admin/market'),
    enabled: admin,
  })
}

export function useUsage(admin: boolean) {
  return useQuery({
    queryKey: usageKey,
    queryFn: () => getJson<Items<UsageRow>>('/api/v1/admin/usage'),
    enabled: admin,
  })
}

export function useServiceHealth(admin: boolean) {
  return useQuery({
    queryKey: ['health'],
    queryFn: () => getJson<Health>('/health'),
    enabled: admin,
  })
}
