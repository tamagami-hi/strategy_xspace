import { type InfiniteData, keepPreviousData, useInfiniteQuery, useMutation, useQuery, useQueryClient } from '@tanstack/react-query'
import { ApiError, type Change, getJson, sendFile, sendJson } from '../client'
import type { LotRises } from '../types/lotRises'
import type { HolidayRow, Items, Me, Page, RateRow, SpecialSessionRow, StockSplitRow } from '../types'
import type {
  AdminAccount,
  AuditRow,
  LotsImported,
  MarketOverview,
  McpClients,
  RateImportState,
  StorageOverview,
} from '../types/admin'
import { forgetKept, keptFor } from '../../pages/shell/kept'
export const meKey = ['auth', 'me']
export const usersKey = ['admin', 'users']
export const ratesKey = ['admin', 'rates']
export const rateImportKey = ['admin', 'rates', 'import']
export const holidaysKey = ['admin', 'holidays']
export const weekendSessionsKey = ['admin', 'weekend-sessions']
export const specialSessionsKey = ['admin', 'special-sessions']
export const stockSplitsKey = ['admin', 'stock-splits']
export const lotRisesKey = ['admin', 'lot-rises']
export const plansKey = ['admin', 'plans']
export const freezesKey = ['admin', 'freezes']
export const lotsKey = ['admin', 'lots']
export const chargesKey = ['admin', 'charges']
export const sessionsKey = ['admin', 'sessions']
export const usageKey = ['admin', 'usage']
export const adminJobsKey = ['admin', 'jobs']
export const auditKey = ['admin', 'audit']
export const eventsKey = ['admin', 'events']
export const eventSpansKey = ['admin', 'event-spans']
export const settingsKey = ['admin', 'settings']
export const marketKey = ['admin', 'market']
export const storageKey = ['admin', 'storage']
export const mcpClientsKey = ['admin', 'mcp-clients']
const SIGN_INS_SHOWN = 20
const SIGNED_OUT = 401
const RATE_IMPORT_POLL_MS = 5_000
export type Pages<Row> = InfiniteData<Page<Row>, string | null>
async function readMe() {
  try {
    const me = await getJson<Me>('/api/v1/auth/me')
    keptFor(me.user.id)
    return me
  } catch (error) {
    if (error instanceof ApiError && error.status === SIGNED_OUT) {
      forgetKept()
    }
    throw error
  }
}
export function useMe() {
  return useQuery({ queryKey: meKey, queryFn: readMe, retryOnMount: false })
}
export function useToken() {
  const client = useQueryClient()
  return async () => (await client.ensureQueryData({ queryKey: meKey, queryFn: readMe })).csrf_token
}
export function useAccounts() {
  return useQuery({ queryKey: usersKey, queryFn: () => getJson<Page<AdminAccount>>('/api/v1/admin/users?limit=500') })
}
export function useRates() {
  return useQuery({ queryKey: ratesKey, queryFn: () => getJson<Items<RateRow>>('/api/v1/admin/risk-free-rates') })
}
export function useRateImport() {
  const client = useQueryClient()
  return useQuery({
    queryKey: rateImportKey,
    queryFn: async () => {
      const before = client.getQueryData<RateImportState>(rateImportKey)
      const state = await getJson<RateImportState>('/api/v1/admin/rates/import')
      if (before?.waiting && !state.waiting) {
        void client.invalidateQueries({ queryKey: ratesKey, exact: true })
        void client.invalidateQueries({ queryKey: meKey })
      }
      return state
    },
    refetchInterval: (query) => (query.state.data?.waiting ? RATE_IMPORT_POLL_MS : false),
  })
}
export function useHolidays() {
  return useQuery({ queryKey: holidaysKey, queryFn: () => getJson<Items<HolidayRow>>('/api/v1/admin/holidays') })
}
export function useWeekendSessions() {
  return useQuery({ queryKey: weekendSessionsKey, queryFn: () => getJson<Items<HolidayRow>>('/api/v1/admin/weekend-sessions') })
}
export function useSpecialSessions() {
  return useQuery({
    queryKey: specialSessionsKey,
    queryFn: () => getJson<Items<SpecialSessionRow>>('/api/v1/admin/special-sessions'),
  })
}
export function useStockSplits() {
  return useQuery({
    queryKey: stockSplitsKey,
    queryFn: () => getJson<Items<StockSplitRow>>('/api/v1/admin/stock-splits'),
  })
}
export function useLotRises() {
  return useQuery({ queryKey: lotRisesKey, queryFn: () => getJson<LotRises>('/api/v1/admin/lot-rises') })
}
export function useItems<Row>(queryKey: string[], path: string) {
  return useQuery({ queryKey, queryFn: () => getJson<Items<Row>>(path) })
}
export function useMarket() {
  return useQuery({ queryKey: marketKey, queryFn: () => getJson<MarketOverview>('/api/v1/admin/market') })
}
export function useStorage() {
  return useQuery({ queryKey: storageKey, queryFn: () => getJson<StorageOverview>('/api/v1/admin/storage') })
}
export function useMcpClients() {
  return useQuery({
    queryKey: mcpClientsKey,
    queryFn: () => getJson<McpClients>('/api/v1/admin/mcp-clients?limit=500'),
  })
}
export function rowsOf<Row>(pages: Pages<Row> | undefined) {
  return pages?.pages.flatMap((page) => page.items) ?? []
}
export function usePages<Row>(
  queryKey: readonly unknown[],
  path: string,
  pollMs?: (rows: Row[]) => number | false,
  keep = false,
) {
  return useInfiniteQuery<Page<Row>, Error, Pages<Row>, readonly unknown[], string | null>({
    queryKey,
    initialPageParam: null,
    queryFn: ({ pageParam }) =>
      getJson<Page<Row>>(pageParam === null ? path : `${path}&cursor=${encodeURIComponent(pageParam)}`),
    getNextPageParam: (last) => last.next_cursor,
    refetchInterval: pollMs && ((query) => pollMs(rowsOf(query.state.data))),
    placeholderData: keep ? keepPreviousData : undefined,
  })
}
function useAuditOf(action: string, actor: string) {
  return useQuery({
    queryKey: [...auditKey, action, actor],
    queryFn: () =>
      getJson<Page<AuditRow>>(
        `/api/v1/admin/audit?action=${action}&actor=${encodeURIComponent(actor)}&limit=${SIGN_INS_SHOWN}`,
      ),
  })
}
export function useSignIns(username: string) {
  const accepted = useAuditOf('sign_in', username)
  const refused = useAuditOf('sign_in_failed', username)
  const rows = [...(accepted.data?.items ?? []), ...(refused.data?.items ?? [])].sort((one, other) => other.at_ts - one.at_ts)
  return { rows, read: accepted.isSuccess && refused.isSuccess, error: accepted.error ?? refused.error }
}
export function useSend<Input, Output>(
  method: Change,
  path: (input: Input) => string,
  body: (input: Input) => unknown,
  refresh: string[][],
) {
  const client = useQueryClient()
  const token = useToken()
  return useMutation({
    mutationFn: async (input: Input) => sendJson<Output>(method, path(input), await token(), body(input)),
    onSuccess: () => Promise.all(refresh.map((queryKey) => client.invalidateQueries({ queryKey }))),
  })
}
export function useLotImport() {
  const client = useQueryClient()
  const token = useToken()
  return useMutation({
    mutationFn: async (file: File) =>
      sendFile<LotsImported>('/api/v1/admin/lot-sizes/import', await token(), file),
    onSuccess: () => client.invalidateQueries({ queryKey: lotsKey }),
  })
}
