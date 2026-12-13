import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query'
import { getJson, sendJson } from '../client'
import type { Catalogue, Items, Page, PlanRow, RunCreated, StrategyDetail, Validated } from '../types'
import type { JobRow, JobTarget, RunBody, RunSummary, SetupSpec, SetupVersion, SharedRun } from '../types/runs'
import { useToken } from './admin'
import { keptFor } from './kept'
import type { Range } from './strategies'

export const jobsKey = ['jobs']
export const runListKey = ['run-list']
export const ACTIVE = ['queued', 'claimed', 'running']
export const FINISHED = ['done', 'failed', 'cancelled']
export const ACCEPTED_NO_DTE = { accepted_warnings: ['W_DTE_NO_EXPIRY'] }
const JOB_POLL_MS = 2_000
const LIST_POLL_MS = 10_000
const ACTIVE_PAGE = 100
export const FINISHED_SHOWN = 4

export async function everyItem<T>(path: string, cursor: string | null = null): Promise<T[]> {
  const page = await getJson<Page<T>>(cursor === null ? path : `${path}&cursor=${encodeURIComponent(cursor)}`)
  return page.next_cursor === null ? page.items : [...page.items, ...(await everyItem<T>(path, page.next_cursor))]
}

export function useStrategy(id: string) {
  return useQuery({
    queryKey: ['strategies', id],
    queryFn: () => getJson<StrategyDetail>(`/api/v1/strategies/${id}`),
    enabled: id !== '',
  })
}

export function useVersion(id: string, version: number | undefined) {
  return useQuery({
    queryKey: ['strategies', id, 'versions', version],
    queryFn: () => getJson<SetupVersion>(`/api/v1/strategies/${id}/versions/${version}`),
    enabled: id !== '' && version !== undefined,
  })
}

export function usePlanChoices(enabled = true) {
  return useQuery({
    queryKey: ['brokerage-plans'],
    queryFn: () => getJson<Items<PlanRow>>('/api/v1/brokerage-plans'),
    enabled,
  })
}

export function useCatalogue(range: Range | null, includeUntrusted: boolean) {
  const untrusted = includeUntrusted ? '&include_untrusted_days=true' : ''
  return useQuery({
    queryKey: ['market', 'underlyings', range?.from, range?.to, includeUntrusted],
    queryFn: () => getJson<Catalogue>(`/api/v1/market/underlyings?from=${range?.from}&to=${range?.to}${untrusted}`),
    enabled: range !== null,
    placeholderData: keptFor('underlyings'),
  })
}

export function useWarnings(key: unknown[], spec: SetupSpec | undefined, enabled: boolean) {
  const token = useToken()
  return useQuery({
    queryKey: ['strategies', 'warnings', ...key],
    queryFn: async () => sendJson<Validated>('POST', '/api/v1/strategies/validate', await token(), { spec }),
    enabled,
  })
}

export function useCreateRun() {
  const token = useToken()
  const client = useQueryClient()
  return useMutation({
    mutationFn: async (run: RunBody) => sendJson<RunCreated>('POST', '/api/v1/runs', await token(), run),
    onSuccess: () =>
      Promise.all([
        client.invalidateQueries({ queryKey: jobsKey }),
        client.invalidateQueries({ queryKey: runListKey }),
      ]),
  })
}

export function useCreatePair() {
  const token = useToken()
  const client = useQueryClient()
  return useMutation({
    mutationFn: async (runs: RunBody[]) =>
      sendJson<{ runs: RunCreated[]; starts_after_ts: number | null }>('POST', '/api/v1/runs/pair', await token(), { runs }),
    onSuccess: () =>
      Promise.all([
        client.invalidateQueries({ queryKey: jobsKey }),
        client.invalidateQueries({ queryKey: runListKey }),
      ]),
  })
}

export function useJobs() {
  return useQuery({
    queryKey: [...jobsKey, 'all'],
    queryFn: async () => ({ items: (await everyItem<JobRow>('/api/v1/jobs?limit=100')).toReversed() }),
    refetchInterval: (query) =>
      query.state.data?.items.some((job) => ACTIVE.includes(job.status)) ? JOB_POLL_MS : false,
  })
}

function onePage(statuses: string[], order: 'newest' | 'finished', limit: number) {
  return () => getJson<Page<JobRow>>(`/api/v1/jobs?status=${statuses.join(',')}&order=${order}&limit=${limit}`)
}

export function useActiveJobs() {
  return useQuery({
    queryKey: [...jobsKey, 'active'],
    queryFn: onePage(ACTIVE, 'newest', ACTIVE_PAGE),
    refetchInterval: (query) => ((query.state.data?.items.length ?? 0) > 0 ? JOB_POLL_MS : false),
  })
}

export function useFinishedJobs() {
  return useQuery({ queryKey: [...jobsKey, 'finished'], queryFn: onePage(FINISHED, 'finished', FINISHED_SHOWN) })
}

export function useRunList() {
  return useQuery({
    queryKey: runListKey,
    queryFn: async () => (await everyItem<RunSummary>('/api/v1/runs?limit=500')).toReversed(),
    refetchInterval: (query) => (query.state.data?.some((run) => ACTIVE.includes(run.status)) ? LIST_POLL_MS : false),
  })
}

export function useSharedRuns() {
  return useQuery({
    queryKey: ['shared'],
    queryFn: async () => (await everyItem<SharedRun>('/api/v1/shared?limit=500')).toReversed(),
  })
}

function sweepCancel(target: JobTarget) {
  return target.sweep_id ? `/api/v1/sweeps/${target.sweep_id}/cancel` : null
}

const CANCEL_ROUTES: Record<string, (target: JobTarget) => string | null> = {
  builder_run: (target) => (target.run_id ? `/api/v1/runs/${target.run_id}/cancel` : null),
  sweep: sweepCancel,
  walk_forward: sweepCancel,
}

export function cancelPath(job: JobRow) {
  const route = ACTIVE.includes(job.status) ? CANCEL_ROUTES[job.kind] : undefined
  return route ? route(job.target) : null
}

export function useCancelJob() {
  const token = useToken()
  const client = useQueryClient()
  return useMutation({
    mutationFn: async (path: string) => sendJson<unknown>('POST', path, await token()),
    onSuccess: () =>
      Promise.all([
        client.invalidateQueries({ queryKey: jobsKey }),
        client.invalidateQueries({ queryKey: runListKey }),
      ]),
  })
}
