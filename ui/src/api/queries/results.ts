import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query'
import { getJson, sendJson } from '../client'
import type { AdjustmentRow, Applied, DayRow, EquityPoint, Metrics, RunDetail, TradesPage } from '../types'
import { useMe } from './admin'
import { jobsKey } from './runs'

const RUN_POLL_MS = 2_000

export interface TradeFilters {
  dte: number[]
  weekdays: string[]
}

export interface SettingsBody {
  slippage_pct?: string
  slippage_scope: 'every_fill' | 'entry_only' | 'exit_only'
  vix: { op: 'above' | 'below'; value_x100: number; at: 'entry' | 'day_open' } | null
  dte: number[] | null
  weekdays: string[] | null
}

export function tradesQuery(view: string, filters: TradeFilters, cursor: string | null) {
  const parts = [`adjustment=${view}`]
  if (filters.dte.length > 0) {
    parts.push(`dte=${[...filters.dte].sort((left, right) => left - right).join(',')}`)
  }
  if (filters.weekdays.length > 0) {
    parts.push(`weekday=${filters.weekdays.join(',')}`)
  }
  parts.push('limit=100')
  if (cursor !== null) {
    parts.push(`cursor=${encodeURIComponent(cursor)}`)
  }
  return parts.join('&')
}

export function useRun(id: string) {
  return useQuery({
    queryKey: ['runs', id],
    queryFn: () => getJson<RunDetail>(`/api/v1/runs/${id}`),
    refetchInterval: (query) => (['queued', 'running'].includes(query.state.data?.status ?? '') ? RUN_POLL_MS : false),
  })
}

export function useMetrics(id: string, view: string, done: boolean) {
  return useQuery({
    queryKey: ['runs', id, 'metrics', view],
    queryFn: () => getJson<{ view: string; metrics: Metrics }>(`/api/v1/runs/${id}/metrics?adjustment=${view}`),
    enabled: done,
  })
}

export function useDaily(id: string, view: string, done: boolean) {
  return useQuery({
    queryKey: ['runs', id, 'daily', view],
    queryFn: () => getJson<{ view: string; days: DayRow[] }>(`/api/v1/runs/${id}/daily?adjustment=${view}`),
    enabled: done,
  })
}

export function useEquity(id: string, view: string, done: boolean) {
  return useQuery({
    queryKey: ['runs', id, 'equity', view],
    queryFn: () => getJson<{ view: string; points: EquityPoint[] }>(`/api/v1/runs/${id}/equity?adjustment=${view}`),
    enabled: done,
  })
}

export function useTrades(id: string, query: string, done: boolean) {
  return useQuery({
    queryKey: ['runs', id, 'trades', query],
    queryFn: () => getJson<TradesPage>(`/api/v1/runs/${id}/trades?${query}`),
    enabled: done,
  })
}

export function useAdjustments(id: string, done: boolean) {
  return useQuery({
    queryKey: ['runs', id, 'adjustments'],
    queryFn: () => getJson<{ current_adjustment_id: string | null; items: AdjustmentRow[] }>(`/api/v1/runs/${id}/adjustments`),
    enabled: done,
  })
}

export function useApply(id: string) {
  const me = useMe()
  const client = useQueryClient()
  return useMutation({
    mutationFn: (settings: SettingsBody) =>
      sendJson<Applied>('POST', `/api/v1/runs/${id}/adjustments`, me.data?.csrf_token ?? '', { settings }),
    onSuccess: () =>
      Promise.all([
        client.invalidateQueries({ queryKey: ['runs', id, 'adjustments'] }),
        client.invalidateQueries({ queryKey: jobsKey }),
      ]),
  })
}
