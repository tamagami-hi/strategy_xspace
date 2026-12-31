import { useQuery } from '@tanstack/react-query'
import { readAtTheMoney } from '../api/queries/whatif'
import { daySeries } from '../replay/charts/daySeries'
import { type ChartSource, sourceKey } from '../replay/charts/source'
import { readDaySeries } from '../replay/charts/useDaySeries'
import type { ReplaySession } from '../replay/useReplaySession'

export function realSeriesKey(id: string, source: ChartSource) {
  const isAtTheMoney = source.kind === 'atm_straddle' || source.kind === 'atm_iv'
  return ['replay', id, 'series', ...(isAtTheMoney ? ['at the forward'] : []), sourceKey(source)]
}

async function read(session: ReplaySession, source: ChartSource) {
  return source.kind === 'atm_straddle' || source.kind === 'atm_iv'
    ? daySeries(await readAtTheMoney(session.id, source.kind))
    : readDaySeries(session, source)
}

export function useRealSeries(session: ReplaySession, source: ChartSource) {
  return useQuery({
    queryKey: realSeriesKey(session.id, source),
    queryFn: () => read(session, source),
    staleTime: Number.POSITIVE_INFINITY,
  })
}
