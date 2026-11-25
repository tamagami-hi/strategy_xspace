import { useQuery } from '@tanstack/react-query'
import { readReplaySeries, readSeries } from '../../api/queries/replay'
import { fieldOf } from './fields'
import { type DaySeries, daySeries, securitySeries } from './daySeries'
import { type ChartSource, sourceKey } from './source'
import type { ReplaySession } from '../useReplaySession'

async function read({ id, date, grid }: ReplaySession, source: ChartSource): Promise<DaySeries> {
  if (source.kind !== 'security') {
    return daySeries(await readReplaySeries(id, source.kind, 'strike' in source ? source.strike : null))
  }
  const { security } = source
  const field = fieldOf(security)
  const asked = { security: security.security_id, date, field, fromTs: grid.first_ts, toTs: grid.last_ts }
  return securitySeries(await readSeries(asked), field)
}

export function useDaySeries(session: ReplaySession, source: ChartSource) {
  return useQuery({
    queryKey: ['replay', session.id, 'series', sourceKey(source)],
    queryFn: () => read(session, source),
    staleTime: Number.POSITIVE_INFINITY,
  })
}
