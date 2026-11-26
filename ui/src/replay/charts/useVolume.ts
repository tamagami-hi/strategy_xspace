import { useQuery } from '@tanstack/react-query'
import { readSeries } from '../../api/queries/replay'
import type { SeriesReply } from '../../api/types/replay'
import type { ReplaySession } from '../useReplaySession'
import type { VolumeSeries } from './barVolume'

const SECOND_MS = 1000
const FIELD = 'volume'

function volumeSeries({ rows }: SeriesReply): VolumeSeries {
  const seconds = rows.map((row) => Math.floor(row.ts / SECOND_MS) * SECOND_MS)
  const kept = seconds.flatMap((second, at) => (seconds[at + 1] === second ? [] : [at]))
  return { ts: kept.map((at) => seconds[at]), volume: kept.map((at) => rows[at][FIELD] ?? null) }
}

export function useVolume({ id, date, grid }: ReplaySession, security: number | null) {
  return useQuery({
    queryKey: ['replay', id, 'volume', security],
    queryFn: async () => {
      if (security === null) {
        throw new Error('no security to read the volume of')
      }
      return volumeSeries(await readSeries({ security, date, field: FIELD, fromTs: grid.first_ts, toTs: grid.last_ts }))
    },
    enabled: security !== null,
    staleTime: Number.POSITIVE_INFINITY,
  })
}
