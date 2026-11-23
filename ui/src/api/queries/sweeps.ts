import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query'
import type { Figure } from '../../charts/PlotlyFigure'
import { paced } from '../paced'
import { getJson, sendJson } from '../client'
import { isGone } from '../gone'
import type { Page } from '../types'
import type { Axes, Surface, Sweep, SweepBody, SweepCreated, Trial } from '../types/sweeps'
import { useToken } from './admin'
import { keptFor } from './kept'
import { ACTIVE, everyItem, jobsKey } from './runs'

const SWEEP_POLL_MS = 2_000
const TRIALS_POLL_MS = 10_000

export function useLifetimeTrials(strategy: string) {
  return useQuery({
    queryKey: ['sweeps', 'lifetime', strategy],
    queryFn: async () => {
      const sweeps = await getJson<Page<Pick<Sweep, 'lifetime_trials'>>>(`/api/v1/sweeps?strategy_id=${strategy}&limit=1`)
      return sweeps.items[0]?.lifetime_trials ?? null
    },
  })
}

export function useSweepList() {
  return useQuery({
    queryKey: ['sweeps', 'list'],
    queryFn: async () => (await everyItem<Sweep>('/api/v1/sweeps?limit=500')).toReversed(),
    refetchInterval: (query) => (query.state.data?.some((sweep) => ACTIVE.includes(sweep.status)) ? SWEEP_POLL_MS : false),
  })
}

export function useCreateSweep() {
  const token = useToken()
  const client = useQueryClient()
  return useMutation({
    mutationFn: async (sweep: SweepBody) => {
      const path = sweep.split ? '/api/v1/sweeps/walk-forward' : '/api/v1/sweeps'
      return sendJson<SweepCreated>('POST', path, await token(), sweep)
    },
    onSuccess: () => client.invalidateQueries({ queryKey: jobsKey }),
  })
}

export function useSweep(id: string) {
  return useQuery({
    queryKey: ['sweeps', id],
    queryFn: () => getJson<Sweep>(`/api/v1/sweeps/${id}`),
    refetchInterval: ({ state: { data, error } }) =>
      ACTIVE.includes(data?.status ?? '') && !isGone(error) ? SWEEP_POLL_MS : false,
  })
}

export function useTrials(id: string, running: boolean) {
  return useQuery({
    queryKey: ['sweeps', id, 'trials'],
    queryFn: () => everyItem<Trial>(`/api/v1/sweeps/${id}/trials?limit=500`),
    refetchInterval: running ? TRIALS_POLL_MS : false,
  })
}

export function useSurface(id: string, axes: Axes) {
  const query = [`x=${encodeURIComponent(axes.x)}`, `y=${encodeURIComponent(axes.y)}`, `metric=${axes.metric}`].join('&')
  return useQuery({
    queryKey: ['sweeps', id, 'surface', axes],
    queryFn: () => getJson<Surface>(`/api/v1/sweeps/${id}/surface?${query}`),
    enabled: axes.x !== axes.y,
    placeholderData: keptFor(id),
  })
}

export function useFigure(id: string, name: string) {
  return useQuery({
    queryKey: ['analyses', id, 'figures', name],
    queryFn: () => paced(() => getJson<Figure>(`/api/v1/analyses/${id}/figures/${encodeURIComponent(name)}`)),
  })
}
