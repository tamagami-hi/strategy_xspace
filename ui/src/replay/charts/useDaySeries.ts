import { useQuery } from '@tanstack/react-query'
import { readIndiaVix, readReplaySeries, readSeries } from '../../api/queries/replay'
import type { Instrument } from '../../api/types/replay'
import { fieldOf } from './fields'
import { type DaySeries, dayReach, daySeries, securitySeries } from './daySeries'
import { type ChartSource, readsServerSeries, sourceKey } from './source'
import type { ReplaySession } from '../useReplaySession'

const NO_VIX = 'India VIX is not in the archive for this day'

async function securityRead({ date, grid }: ReplaySession, security: Instrument): Promise<DaySeries> {
  const field = fieldOf(security)
  const asked = { key: security.key, date, field, ...dayReach(grid) }
  return securitySeries(await readSeries(asked), field)
}

export async function readDaySeries(session: ReplaySession, source: ChartSource): Promise<DaySeries> {
  if (source.kind === 'security' || source.kind === 'future') {
    return securityRead(session, source.security)
  }
  if (source.kind === 'vix' && session.chain === null && session.source !== 'candles') {
    const vix = await readIndiaVix(session.date)
    if (vix === null) {
      throw new Error(NO_VIX)
    }
    return securityRead(session, vix)
  }
  if (source.kind === 'candle_future') {
    return daySeries(await readReplaySeries(session.id, 'future', null, source.expiry))
  }
  return daySeries(await readReplaySeries(session.id, source.kind, 'strike' in source ? source.strike : null))
}

export function useDaySeries(session: ReplaySession, source: ChartSource) {
  return useQuery({
    queryKey: ['replay', session.id, 'series', sourceKey(source)],
    queryFn: () => readDaySeries(session, source),
    enabled: readsServerSeries(source),
    staleTime: Number.POSITIVE_INFINITY,
  })
}
