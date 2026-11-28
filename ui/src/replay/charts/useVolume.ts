import { useQuery } from '@tanstack/react-query'
import { readSeries } from '../../api/queries/replay'
import type { ReplaySession } from '../useReplaySession'
import { marketVolumes } from './barVolume'

const FIELD = 'volume'

export function useVolume({ id, date, grid }: ReplaySession, security: number | null) {
  return useQuery({
    queryKey: ['replay', id, 'volume', security],
    queryFn: async () => {
      if (security === null) {
        throw new Error('no security to read the volume of')
      }
      return marketVolumes(await readSeries({ security, date, field: FIELD, fromTs: grid.first_ts, toTs: grid.last_ts }))
    },
    enabled: security !== null,
    staleTime: Number.POSITIVE_INFINITY,
  })
}
