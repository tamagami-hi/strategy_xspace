import { useQuery } from '@tanstack/react-query'
import { readStraddleVwap } from '../../api/queries/replay'
import type { ReplaySession } from '../useReplaySession'
import { daySeries } from './daySeries'

const KIND = 'straddle'

export function useStraddleVwap({ id }: ReplaySession, strike: number | null, width: number) {
  return useQuery({
    queryKey: ['replay', id, 'vwap', KIND, strike, width],
    queryFn: async () => {
      if (strike === null) {
        throw new Error('no strike to read the straddle VWAP of')
      }
      return daySeries(await readStraddleVwap(id, strike, width))
    },
    enabled: strike !== null,
    staleTime: Number.POSITIVE_INFINITY,
  })
}
