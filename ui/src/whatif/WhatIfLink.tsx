import { Link } from '@tanstack/react-router'
import { istTime } from '../format/time'
import type { ReplaySession } from '../replay/useReplaySession'
import { addressOf } from './address'

const MINUTE_MS = 60_000

export function WhatIfLink({ session, position }: { session: ReplaySession; position: number }) {
  const { chain, underlying, date, source = 'seconds' } = session
  if (chain === null) {
    return null
  }
  const minute = istTime(Math.floor(position / MINUTE_MS) * MINUTE_MS)
  return (
    <Link to="/what-if" search={addressOf({ underlying, date, minute, source })} data-variant="secondary">
      What if, from this minute
    </Link>
  )
}
