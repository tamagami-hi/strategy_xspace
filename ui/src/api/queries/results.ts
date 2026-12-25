import { type InfiniteData, useInfiniteQuery, useMutation, useQueries, useQuery, useQueryClient } from '@tanstack/react-query'
import { useEffect } from 'react'
import { getJson, sendJson } from '../client'
import { isGone } from '../gone'
import type {
  AdjustmentRow,
  Applied,
  Breakdown,
  BreakdownBy,
  DaysPage,
  EquityCurve,
  EventRow,
  FillRow,
  Metrics,
  Page,
  RunDetail,
  Settings,
  TradesPage,
} from '../types'
import type { PositionsPage, TradeUnit } from '../types/positions'
import type { SlippageAnalysis } from '../types/slippage'
import type { Unknowns } from '../types/unknowns'
import { useMe, useToken } from './admin'
import { keptFor } from './kept'
import { jobsKey } from './runs'

const RUN_POLL_MS = 2_000
export const PAGE_ROWS = 500
const MOST_FILL_PAGES = 20

export interface TradeFilters {
  dte: number[]
  moreDte: string
  weekdays: string[]
  month: string
  leg: string
  exitReason: string
  result: '' | 'win' | 'loss'
  from: string
  to: string
}

export const NO_TRADE_FILTERS: TradeFilters = {
  dte: [],
  moreDte: '',
  weekdays: [],
  month: '',
  leg: '',
  exitReason: '',
  result: '',
  from: '',
  to: '',
}

export interface EventFilters {
  date: string
  kind: string
}

export type SettingsBody = Partial<Omit<Settings, 'slippage_pct_ppb' | 'slippage_scope'>> &
  Pick<Settings, 'slippage_scope'> & { slippage_pct?: string }

export interface ShareRow {
  grantee: { id: string; username: string }
  created_ts: number
}

export function typedDte(text: string) {
  const parts = text.split(',').map((part) => part.trim())
  const typed = parts.filter((part) => part !== '')
  return typed.every((part) => /^\d+$/.test(part)) ? typed.map(Number) : null
}

export function chosenDte(filters: Pick<TradeFilters, 'dte' | 'moreDte'>) {
  const typed = typedDte(filters.moreDte) ?? []
  return [...new Set([...filters.dte, ...typed])].sort((left, right) => left - right)
}

function shownLeg(leg: string) {
  const shown = Number(leg)
  return Number.isInteger(shown) && shown >= 1 ? shown - 1 : null
}

function filterParts(filters: TradeFilters) {
  const dte = chosenDte(filters)
  const leg = shownLeg(filters.leg)
  return [
    dte.length > 0 ? `dte=${dte.join(',')}` : '',
    filters.weekdays.length > 0 ? `weekday=${filters.weekdays.join(',')}` : '',
    filters.month ? `month=${filters.month}` : '',
    filters.from ? `date_from=${filters.from}` : '',
    filters.to ? `date_to=${filters.to}` : '',
    filters.leg && leg !== null ? `leg=${leg}` : '',
    filters.exitReason ? `exit_reason=${filters.exitReason}` : '',
    filters.result ? `result=${filters.result}` : '',
  ].filter((part) => part !== '')
}

function pageParts(limit: number, cursor: string | null) {
  return [`limit=${limit}`, ...(cursor === null ? [] : [`cursor=${encodeURIComponent(cursor)}`])]
}

export function tradesQuery(view: string, filters: TradeFilters, cursor: string | null, limit = PAGE_ROWS) {
  return [`adjustment=${view}`, ...filterParts(filters), ...pageParts(limit, cursor)].join('&')
}

export function eventsQuery(filters: EventFilters, cursor: string | null) {
  const kept = [
    filters.date ? `date=${filters.date}` : '',
    filters.kind ? `kind=${encodeURIComponent(filters.kind)}` : '',
  ].filter((part) => part !== '')
  return [...kept, ...pageParts(PAGE_ROWS, cursor)].join('&')
}

export function runKey(id: string | undefined) {
  return ['runs', id]
}

const UNFINISHED = ['queued', 'running']

export function isUnfinished(run: RunDetail | undefined) {
  return UNFINISHED.includes(run?.status ?? '')
}

function runQuery(id: string) {
  return {
    queryKey: runKey(id),
    queryFn: () => getJson<RunDetail>(`/api/v1/runs/${id}`),
    refetchInterval: ({ state: { data, error } }: { state: { data?: RunDetail; error: Error | null } }) =>
      isUnfinished(data) && !isGone(error) ? RUN_POLL_MS : false,
  }
}

export function useRun(id: string) {
  return useQuery(runQuery(id))
}

export function useRuns(ids: string[]) {
  return useQueries({ queries: ids.map(runQuery) })
}

export function useMetrics(id: string, view: string, done: boolean) {
  return useQuery({
    queryKey: ['runs', id, 'metrics', view],
    queryFn: () => getJson<{ view: string; metrics: Metrics; unknown?: Unknowns }>(`/api/v1/runs/${id}/metrics?adjustment=${view}`),
    enabled: done,
    placeholderData: keptFor(id, view),
  })
}

export function useDaily(id: string, view: string, done: boolean) {
  return useQuery({
    queryKey: ['runs', id, 'daily', view],
    queryFn: () => getJson<DaysPage>(`/api/v1/runs/${id}/daily?adjustment=${view}`),
    enabled: done,
    placeholderData: keptFor(id, view),
  })
}

export function useEquity(id: string, view: string, done: boolean) {
  return useQuery({
    queryKey: ['runs', id, 'equity', view],
    queryFn: () => getJson<EquityCurve>(`/api/v1/runs/${id}/equity?adjustment=${view}`),
    enabled: done,
    placeholderData: keptFor(id, view),
  })
}

export function useWholeEquity(id: string, view: string, wanted: boolean) {
  return useQuery({
    queryKey: ['runs', id, 'equity', view, 'whole'],
    queryFn: () => getJson<EquityCurve>(`/api/v1/runs/${id}/equity?adjustment=${view}&most_points=all`),
    enabled: wanted,
  })
}

function fillsRead({ pages }: InfiniteData<Page<FillRow>>) {
  return { items: pages.flatMap((page) => page.items), total: pages[0].total }
}

export function useEveryFill(id: string) {
  const fills = useInfiniteQuery({
    queryKey: ['runs', id, 'fills'],
    queryFn: ({ pageParam }) => getJson<Page<FillRow>>(`/api/v1/runs/${id}/fills?${pageParts(PAGE_ROWS, pageParam).join('&')}`),
    initialPageParam: null as string | null,
    getNextPageParam: (page, read) => (read.length < MOST_FILL_PAGES ? page.next_cursor : null),
    select: fillsRead,
    staleTime: Number.POSITIVE_INFINITY,
  })
  const { data, hasNextPage, isFetching, isError, fetchNextPage } = fills
  useEffect(() => {
    if (hasNextPage && !isFetching && !isError) {
      void fetchNextPage()
    }
  }, [data, hasNextPage, isFetching, isError, fetchNextPage])
  return fills
}

export function useTrades(id: string, query: string, done: boolean) {
  return useQuery({
    queryKey: ['runs', id, 'trades', query],
    queryFn: () => getJson<TradesPage>(`/api/v1/runs/${id}/trades?${query}`),
    enabled: done,
  })
}

export function usePositionPages(id: string, view: string, filters: TradeFilters, wanted = true) {
  return useInfiniteQuery({
    queryKey: ['runs', id, 'position-pages', view, tradesQuery(view, filters, null)],
    queryFn: ({ pageParam }) =>
      getJson<PositionsPage>(`/api/v1/runs/${id}/positions?${tradesQuery(view, filters, pageParam)}`),
    initialPageParam: null as string | null,
    getNextPageParam: (page) => page.next_cursor,
    placeholderData: keptFor(id, view),
    enabled: wanted,
  })
}

export function useDayEvents(id: string, date: string) {
  return useQuery({
    queryKey: ['runs', id, 'day-events', date],
    queryFn: () => getJson<Page<EventRow>>(`/api/v1/runs/${id}/events?date=${date}&limit=${PAGE_ROWS}`),
  })
}

export function useEventPages(id: string, filters: EventFilters) {
  return useInfiniteQuery({
    queryKey: ['runs', id, 'event-pages', eventsQuery(filters, null)],
    queryFn: ({ pageParam }) => getJson<Page<EventRow>>(`/api/v1/runs/${id}/events?${eventsQuery(filters, pageParam)}`),
    initialPageParam: null as string | null,
    getNextPageParam: (page) => page.next_cursor,
    placeholderData: keptFor(id),
  })
}

export function useBreakdown(id: string, view: string, by: BreakdownBy, count: TradeUnit) {
  const counted = count === 'legs' ? '' : `&count=${count}`
  return useQuery({
    queryKey: ['runs', id, 'breakdown', view, by, count],
    queryFn: () => getJson<Breakdown>(`/api/v1/runs/${id}/breakdown?adjustment=${view}&by=${by}${counted}`),
    placeholderData: keptFor(id, view),
  })
}

export function usePositions(id: string, view: string, asked: string, wanted: boolean) {
  return useQuery({
    queryKey: ['runs', id, 'positions', view, asked],
    queryFn: () => getJson<PositionsPage>(`/api/v1/runs/${id}/positions?adjustment=${view}&${asked}`),
    placeholderData: keptFor(id, view),
    enabled: wanted,
  })
}

export function useSlippage(id: string, view: string) {
  return useQuery({
    queryKey: ['runs', id, 'slippage', view],
    queryFn: () =>
      getJson<{ view: string; slippage: SlippageAnalysis }>(`/api/v1/runs/${id}/slippage?adjustment=${view}`),
  })
}

export function useAdjustments(id: string, done: boolean) {
  return useQuery({
    queryKey: ['runs', id, 'adjustments'],
    queryFn: () =>
      getJson<{ current_adjustment_id: string | null; items: AdjustmentRow[] }>(`/api/v1/runs/${id}/adjustments`),
    enabled: done,
  })
}

export function useApply(id: string) {
  const token = useToken()
  const client = useQueryClient()
  return useMutation({
    mutationFn: async ({ special_sessions: special, ...settings }: SettingsBody) =>
      sendJson<Applied>('POST', `/api/v1/runs/${id}/adjustments`, await token(), {
        settings,
        ...(special === undefined ? {} : { special_sessions: special }),
      }),
    onSuccess: () =>
      Promise.all([
        client.invalidateQueries({ queryKey: ['runs', id, 'adjustments'] }),
        client.invalidateQueries({ queryKey: ['runs', id], exact: true }),
        client.invalidateQueries({ queryKey: jobsKey }),
      ]),
  })
}

export function sharesKey(id: string) {
  return ['runs', id, 'shares']
}

export function useShares(id: string, enabled: boolean) {
  return useQuery({
    queryKey: sharesKey(id),
    queryFn: () => getJson<{ items: ShareRow[] }>(`/api/v1/runs/${id}/shares`),
    enabled,
  })
}

export type Access = 'owner' | 'grantee' | 'admin' | 'checking'

export function useAccess(run: Pick<RunDetail, 'shared_by' | 'owner'>): Access {
  const me = useMe()
  if (run.shared_by !== null) {
    return 'grantee'
  }
  if (me.data === undefined) {
    return 'checking'
  }
  if (me.data.user.role !== 'admin') {
    return 'owner'
  }
  return run.owner.username === me.data.user.username ? 'owner' : 'admin'
}
