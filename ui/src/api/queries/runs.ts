import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query'
import { getJson, sendJson } from '../client'
import type { Items, Job, NewRun, Page, PlanRow, RunCreated, StrategyDetail, StrategyVersion } from '../types'
import { useMe } from './admin'

export const jobsKey = ['jobs']
const ACTIVE = ['queued', 'claimed', 'running']
const JOB_POLL_MS = 2_000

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
    onSuccess: () => client.invalidateQueries({ queryKey: jobsKey }),
  })
}

export function useJobs() {
  return useQuery({
    queryKey: jobsKey,
    queryFn: () => getJson<Page<Job>>('/api/v1/jobs?limit=100'),
    refetchInterval: (query) =>
      query.state.data?.items.some((job) => ACTIVE.includes(job.status)) ? JOB_POLL_MS : false,
  })
}

export function useCancelRun() {
  const me = useMe()
  const client = useQueryClient()
  return useMutation({
    mutationFn: (run: string) => sendJson<unknown>('POST', `/api/v1/runs/${run}/cancel`, me.data?.csrf_token ?? ''),
    onSuccess: () => client.invalidateQueries({ queryKey: jobsKey }),
  })
}
