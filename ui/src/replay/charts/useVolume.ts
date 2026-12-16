import { useQuery } from '@tanstack/react-query'
import { readSeries } from '../../api/queries/replay'
import type { ReplaySession } from '../useReplaySession'
import { marketVolumes } from './minuteVwap'
import { dayReach } from './daySeries'

const FIELD = 'volume'

export function useVolume({ id, date, grid }: ReplaySession, key: string | null) {
  return useQuery({
    queryKey: ['replay', id, 'volume', key],
    queryFn: async () => {
      if (key === null) {
        throw new Error('no instrument to read the volume of')
      }
      return marketVolumes(await readSeries({ key, date, field: FIELD, ...dayReach(grid) }))
    },
    enabled: key !== null,
    staleTime: Number.POSITIVE_INFINITY,
  })
}
