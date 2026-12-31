import { useQuery } from '@tanstack/react-query'
import { useEffect, useState } from 'react'
import { ApiError, getJson } from '../api/client'

export interface Asked {
  subject: string
  path: string
}

const MOVED = 'what_if_moved'

export function hasMovedOn(error: Error | null) {
  return error instanceof ApiError && error.code === MOVED
}

export function useAnswer<Answer>(asked: Asked | null, isSeen = true, againAfter?: (last: Answer | undefined) => number) {
  const path = asked?.path ?? null
  const subject = asked?.subject ?? null
  const [last, setLast] = useState<{ subject: string | null; answer: Answer } | null>(null)
  const { data, error } = useQuery({
    queryKey: ['what-if', path],
    queryFn: () => getJson<Answer>(path ?? ''),
    enabled: path !== null && isSeen,
    staleTime: Number.POSITIVE_INFINITY,
    refetchInterval: ({ state }) => againAfter?.(state.data) ?? false,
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
