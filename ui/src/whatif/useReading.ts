import { useQuery } from '@tanstack/react-query'
import { useEffect, useState } from 'react'
import { ApiError, getJson } from '../api/client'
import type { ReadingAnswer, WhatIfLineName } from '../api/types/whatif'

export interface ReadingAsked {
  replay: string
  version: number
  line: WhatIfLineName
  ts: number
  contract: string
}

const MOVED = 'what_if_moved'

function readingPath({ replay, version, line, ts, contract }: ReadingAsked) {
  return `/api/v1/replays/${replay}/what-if/reading?line=${line}&ts=${ts}&contract=${encodeURIComponent(contract)}&version=${version}`
}

function hasMovedOn(error: Error | null) {
  return error instanceof ApiError && error.code === MOVED
}

export function useReading(asked: ReadingAsked | null) {
  const path = asked === null ? null : readingPath(asked)
  const subject = asked === null ? null : `${asked.replay} ${asked.line} ${asked.contract}`
  const [last, setLast] = useState<{ subject: string | null; answer: ReadingAnswer } | null>(null)
  const { data, error } = useQuery({
    queryKey: ['what-if', 'reading', path],
    queryFn: () => getJson<ReadingAnswer>(path ?? ''),
    enabled: path !== null,
    staleTime: Number.POSITIVE_INFINITY,
  })
  useEffect(() => {
    if (data !== undefined) {
      setLast({ subject, answer: data })
    }
  }, [data, subject])
  const problem = hasMovedOn(error) ? null : error
  return {
    data: data ?? (last?.subject === subject ? last.answer : undefined),
    error: problem,
    isError: problem !== null,
  }
}
