import { useQuery } from '@tanstack/react-query'
import { readStraddleVwap } from '../../api/queries/replay'
import type { ReplaySession } from '../useReplaySession'
import { daySeries } from './daySeries'

export type StraddleSource = { kind: 'straddle'; strike: number } | { kind: 'atm_straddle' }

export function useStraddleVwap({ id }: ReplaySession, source: StraddleSource | null, width: number) {
  const strike = source?.kind === 'straddle' ? source.strike : null
  return useQuery({
    queryKey: ['replay', id, 'vwap', source?.kind ?? null, strike, width],
    queryFn: async () => {
      if (source === null) {
        throw new Error('no straddle to read the VWAP of')
      }
      return daySeries(await readStraddleVwap(id, source.kind, strike, width))
    },
    enabled: source !== null,
    staleTime: Number.POSITIVE_INFINITY,
  })
}
