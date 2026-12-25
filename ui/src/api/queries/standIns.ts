import { useQuery } from '@tanstack/react-query'
import { getJson } from '../client'
import type { StandInsFound } from '../types/runs'
import { keptFor } from './kept'
import type { Range } from './strategies'

const ONE_MINUTE = '1m'

export type StandInsMode = 'per_second' | 'ohlc' | 'hybrid'

export interface StandInsAsked {
  strategy: string
  version: number | undefined
  range: Range | null
  mode: StandInsMode | null
  timeframe: string
  includeUntrusted: boolean
}

function pathOf({ strategy, version, range, mode, timeframe, includeUntrusted }: StandInsAsked) {
  const bars = mode === 'per_second' ? '' : `&bar_timeframe=${timeframe || ONE_MINUTE}`
  const untrusted = includeUntrusted ? '&include_untrusted_days=true' : ''
  const asked = `from=${range?.from}&to=${range?.to}&data_mode=${mode}${bars}${untrusted}`
  return `/api/v1/strategies/${strategy}/versions/${version}/stand-ins?${asked}`
}

export function useStandIns(asked: StandInsAsked) {
  const { strategy, version, range, mode } = asked
  const path = pathOf(asked)
  return useQuery({
    queryKey: ['stand-ins', strategy, version, path],
    queryFn: () => getJson<StandInsFound>(path),
    enabled: strategy !== '' && version !== undefined && range !== null && mode !== null,
    placeholderData: keptFor(strategy),
  })
}
