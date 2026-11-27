import { useQuery } from '@tanstack/react-query'
import { readReplaySeries, readSeries } from '../../api/queries/replay'
import type { SeriesReply } from '../../api/types/replay'
import type { ReplaySession } from '../useReplaySession'
import type { VolumeSeries } from './barVolume'
import type { ReplaySeriesReply } from './daySeries'

const SECOND_MS = 1000
const FIELD = 'volume'

export type VolumeSource = { kind: 'security'; security: number } | { kind: 'straddle'; strike: number } | { kind: 'atm_straddle' }

function lastOfEachSecond(seconds: readonly number[]) {
  return seconds.flatMap((second, at) => (seconds[at + 1] === second ? [] : [at]))
}

function volumeSeries({ rows }: SeriesReply): VolumeSeries {
  const seconds = rows.map((row) => Math.floor(row.ts / SECOND_MS) * SECOND_MS)
  const kept = lastOfEachSecond(seconds)
  return { ts: kept.map((at) => seconds[at]), volume: kept.map((at) => rows[at][FIELD] ?? null) }
}

export function straddleVolumes({ from_ts, after, value, strike }: ReplaySeriesReply): VolumeSeries {
  const seconds = after.map((each) => from_ts + each * SECOND_MS)
  const kept = lastOfEachSecond(seconds)
  const series = { ts: kept.map((at) => seconds[at]), volume: kept.map((at) => value[at]) }
  return strike === undefined ? series : { ...series, strike: kept.map((at) => strike[at]) }
}

async function read({ id, date, grid }: ReplaySession, source: VolumeSource): Promise<VolumeSeries> {
  switch (source.kind) {
    case 'security':
      return volumeSeries(await readSeries({ security: source.security, date, field: FIELD, fromTs: grid.first_ts, toTs: grid.last_ts }))
    case 'straddle':
      return straddleVolumes(await readReplaySeries(id, 'straddle_volume', source.strike))
    case 'atm_straddle':
      return straddleVolumes(await readReplaySeries(id, 'atm_straddle_volume', null))
  }
}

function keyOf(source: VolumeSource | null) {
  switch (source?.kind) {
    case undefined:
      return null
    case 'security':
      return source.security
    case 'straddle':
      return `straddle ${source.strike}`
    case 'atm_straddle':
      return source.kind
  }
}

export function useVolume(session: ReplaySession, source: VolumeSource | null) {
  return useQuery({
    queryKey: ['replay', session.id, 'volume', keyOf(source)],
    queryFn: () => {
      if (source === null) {
        throw new Error('no security to read the volume of')
      }
      return read(session, source)
    },
    enabled: source !== null,
    staleTime: Number.POSITIVE_INFINITY,
  })
}
