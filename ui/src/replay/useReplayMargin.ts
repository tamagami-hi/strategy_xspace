import { useQuery } from '@tanstack/react-query'
import { useEffect, useState } from 'react'
import { readReplayMargin } from '../api/queries/replay'
import type { ReplayMargin } from '../api/types/replay'

const RETRY_AFTER_MS = 60_000

interface Ask {
  replay: string
  ts: number
  fills: number
}

function outside(answer: ReplayMargin | undefined, failed: boolean, asked: number, ts: number) {
  const from = answer?.ts ?? asked
  const until = failed ? asked + RETRY_AFTER_MS : (answer?.next_ts ?? null)
  return ts < from || (until !== null && ts >= until)
}

function heldBefore(replay: string, bound: number) {
  return (previous: ReplayMargin | undefined, query: { queryKey: readonly unknown[] } | undefined) =>
    previous !== undefined && query?.queryKey[1] === replay && previous.ts <= bound ? previous : undefined
}

export function useReplayMargin(replay: string, ts: number, fills: number) {
  const [ask, setAsk] = useState<Ask | null>(null)
  const traded = fills > 0
  const current = traded && ask !== null && ask.replay === replay && ask.ts <= ts ? ask : null
  const query = useQuery({
    queryKey: ['replay', replay, 'margin', current?.ts ?? null],
    queryFn: () => readReplayMargin(replay, current?.ts ?? ts),
    enabled: current !== null,
    placeholderData: heldBefore(replay, current?.ts ?? ts),
    staleTime: Number.POSITIVE_INFINITY,
  })
  const answer = query.isPlaceholderData ? undefined : query.data
  const due =
    traded && (current === null || current.fills !== fills || (!query.isFetching && outside(answer, query.isError, current.ts, ts)))
  useEffect(() => {
    if (due) {
      setAsk({ replay, ts, fills })
    }
  }, [due, replay, ts, fills])
  return { ...query, traded }
}

export type MarginRead = ReturnType<typeof useReplayMargin>
