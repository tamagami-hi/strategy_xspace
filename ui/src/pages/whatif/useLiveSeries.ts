import { useQueryClient } from '@tanstack/react-query'
import { useEffect, useRef } from 'react'
import type { WhatIfState } from '../../api/types/whatif'
import type { ReplaySession } from '../../replay/useReplaySession'

export function useLiveSeries({ id, live }: ReplaySession, state: WhatIfState | null) {
  const client = useQueryClient()
  const minute = live === undefined ? 0 : Math.max(state?.minute_ts ?? 0, state?.refused?.ts ?? 0)
  const read = useRef(minute)
  useEffect(() => {
    if (minute > read.current && read.current > 0) {
      void client.invalidateQueries({ queryKey: ['replay', id, 'series'] })
    }
    read.current = minute
  }, [client, id, minute])
}
