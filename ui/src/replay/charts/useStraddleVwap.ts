import { useQuery } from '@tanstack/react-query'
import { readStraddleVwap } from '../../api/queries/replay'
import type { ReplaySession } from '../useReplaySession'
import { daySeries } from './daySeries'

export const ATM = 'atm'

export type StraddleAsked = number | typeof ATM

export function useStraddleVwap({ id }: ReplaySession, asked: StraddleAsked | null) {
  return useQuery({
    queryKey: ['replay', id, 'vwap', asked],
    queryFn: async () => {
      if (asked === null) {
        throw new Error('no straddle to read the VWAP of')
      }
      return daySeries(await readStraddleVwap(id, asked === ATM ? null : asked))
    },
    enabled: asked !== null,
    staleTime: Number.POSITIVE_INFINITY,
  })
}
