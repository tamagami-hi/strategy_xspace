import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query'
import { getJson, sendJson } from '../client'
import type { Items, NewRun, Page, PlanRow, RunCreated, StrategyDetail, StrategyVersion } from '../types'
import type { JobRow, JobTarget, RunSummary, SharedRun } from '../types/runs'
import { useMe } from './admin'

export const jobsKey = ['jobs']
export const runListKey = ['run-list']
export const ACTIVE = ['queued', 'claimed', 'running']
const JOB_POLL_MS = 2_000
const LIST_POLL_MS = 10_000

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
    queryFn: () => getJson<StrategyVersion>(`/api/v1/strategies/${id}/versions/${version}`),
    enabled: id !== '' && version !== undefined,
  })
}

export function usePlanChoices(admin: boolean) {
  return useQuery({
    queryKey: ['admin', 'plans'],
    queryFn: () => getJson<Items<PlanRow>>('/api/v1/admin/brokerage-plans'),
    enabled: admin,
  })
}

export function useCreateRun() {
  const me = useMe()
  const client = useQueryClient()
  return useMutation({
    mutationFn: (run: NewRun) => sendJson<RunCreated>('POST', '/api/v1/runs', me.data?.csrf_token ?? '', run),
    onSuccess: () =>
      Promise.all([
        client.invalidateQueries({ queryKey: jobsKey }),
        client.invalidateQueries({ queryKey: runListKey }),
      ]),
  })
}

export function useJobs() {
  return useQuery({
    queryKey: jobsKey,
    queryFn: async () => ({ items: (await everyItem<JobRow>('/api/v1/jobs?limit=100')).toReversed() }),
    refetchInterval: (query) =>
      query.state.data?.items.some((job) => ACTIVE.includes(job.status)) ? JOB_POLL_MS : false,
  })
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
  const me = useMe()
  const client = useQueryClient()
  return useMutation({
    mutationFn: (path: string) => sendJson<unknown>('POST', path, me.data?.csrf_token ?? ''),
    onSuccess: () =>
      Promise.all([
        client.invalidateQueries({ queryKey: jobsKey }),
        client.invalidateQueries({ queryKey: runListKey }),
      ]),
  })
}
