import { useQuery } from '@tanstack/react-query'
import { everyItem, runListKey } from '../../api/queries/runs'
import type { RunSummary } from '../../api/types/runs'
import type { Sweep } from '../../api/types/sweeps'

export function useStrategyRuns(id: string) {
  return useQuery({
    queryKey: [...runListKey, 'strategy', id],
    queryFn: async () => (await everyItem<RunSummary>(`/api/v1/runs?strategy_id=${id}&limit=500`)).toReversed(),
  })
}

export function useStrategySweeps(id: string) {
  return useQuery({
    queryKey: ['sweeps', 'strategy', id],
    queryFn: async () => (await everyItem<Sweep>(`/api/v1/sweeps?strategy_id=${id}&limit=500`)).toReversed(),
  })
}
