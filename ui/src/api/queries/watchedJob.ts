import { useQuery, useQueryClient } from '@tanstack/react-query'
import type { AdminJob } from '../types/admin'
import { adminJobsKey } from './admin'
import { ACTIVE, everyItem } from './runs'

const WATCHED_POLL_MS = 2_000

async function activeJob(id: string) {
  for (const status of ACTIVE) {
    const jobs = await everyItem<AdminJob>(`/api/v1/admin/jobs?limit=100&status=${status}`)
    const found = jobs.find((job) => job.job_id === id)
    if (found) {
      return found
    }
  }
  return null
}

export function useWatchedJob(id: string | null, refreshOnEnd: string[][]) {
  const client = useQueryClient()
  return useQuery({
    queryKey: [...adminJobsKey, 'watched', id],
    queryFn: async () => {
      const job = await activeJob(id ?? '')
      if (job === null) {
        await Promise.all(refreshOnEnd.map((queryKey) => client.invalidateQueries({ queryKey })))
      }
      return job
    },
    enabled: id !== null,
    refetchInterval: (query) => (query.state.data === null ? false : WATCHED_POLL_MS),
  })
}
