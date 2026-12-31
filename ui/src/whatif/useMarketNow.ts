import { useQueryClient } from '@tanstack/react-query'
import { type RefObject, useEffect } from 'react'
import { watchLiveChain } from '../api/queries/live'
import { type ChartSource, sourceKey } from '../replay/charts/source'
import type { ReplaySession } from '../replay/useReplaySession'
import { type Grow, NOTHING_HEARD, followsTheMarket, grownBy } from './charts/forming'
import type { WhatIfPane } from './charts/whatIfPane'

const nothing: Grow = () => NOTHING_HEARD

export function useMarketNow(pane: RefObject<WhatIfPane | null>, { session, source }: { session: ReplaySession; source: ChartSource }, onDrawn: () => void) {
  const client = useQueryClient()
  const { underlying, date } = session
  const { first_ts: opens, last_ts: closes } = session.grid
  const expiry = session.chain?.expiry ?? null
  const isFollowed = session.live?.snapshot === false && followsTheMarket(source)
  useEffect(() => {
    if (!isFollowed) {
      return undefined
    }
    const draw = (grow: Grow) => {
      pane.current?.drawNow(grow)
      onDrawn()
    }
    const day = { source, date, expiry, opens, closes }
    const stop = watchLiveChain(client, underlying, (chain) => draw(chain === null ? nothing : grownBy(chain, day)))
    return () => {
      stop()
      draw(nothing)
    }
  }, [client, isFollowed, sourceKey(source), underlying, date, expiry, opens, closes])
}
