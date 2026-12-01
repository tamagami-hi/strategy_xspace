import { keepPreviousData, useQuery } from '@tanstack/react-query'
import { useEffect, useState } from 'react'
import { readReplayMargin } from '../api/queries/replay'
import type { ReplayMargin } from '../api/types/replay'

interface Ask {
  replay: string
  ts: number
  fills: number
}

function outside(answer: ReplayMargin | undefined, asked: number, ts: number) {
  const from = answer?.ts ?? asked
  const until = answer?.next_ts ?? null
  return ts < from || (until !== null && ts >= until)
}

export function useReplayMargin(replay: string, ts: number, fills: number) {
  const [ask, setAsk] = useState<Ask | null>(null)
  const traded = fills > 0
  const current = traded && ask?.replay === replay ? ask : null
  const query = useQuery({
    queryKey: ['replay', replay, 'margin', current?.ts ?? null],
    queryFn: () => readReplayMargin(replay, current?.ts ?? ts),
    enabled: current !== null,
    placeholderData: keepPreviousData,
    staleTime: Number.POSITIVE_INFINITY,
  })
  const answer = query.isPlaceholderData ? undefined : query.data
  const due = traded && (current === null || current.fills !== fills || (!query.isFetching && outside(answer, current.ts, ts)))
  useEffect(() => {
    if (due) {
      setAsk({ replay, ts, fills })
    }
  }, [due, replay, ts, fills])
  return { ...query, traded }
}

export type MarginRead = ReturnType<typeof useReplayMargin>
