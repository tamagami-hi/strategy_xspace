import { useQueryClient } from '@tanstack/react-query'
import { useEffect, useRef, useState } from 'react'
import { ApiError } from '../api/client'
import { useCloseReplay, useOpenReplay } from '../api/queries/replay'
import { marketStatusKey } from '../api/queries/session'
import type { Instrument, NewReplay, ReplayGrid } from '../api/types/replay'

export interface OpenAsked {
  replay: NewReplay
  spotKind: Instrument['kind']
  attached: string | null
  plan: string | null
}

export interface ReplaySession {
  id: string
  grid: ReplayGrid
  date: string
  underlying: string
  spotKind: Instrument['kind']
  attached: string | null
  plan: string | null
}

const NOT_FOUND = 404
const ELSEWHERE = 'An older replay of yours was closed first.'

function goneAlready(error: unknown) {
  if (!(error instanceof ApiError && error.status === NOT_FOUND)) {
    throw error
  }
}

export function isMarketOpen(error: Error | null) {
  return error instanceof ApiError && error.code === 'market_open'
}

export function useReplaySession() {
  const opening = useOpenReplay()
  const closing = useCloseReplay()
  const client = useQueryClient()
  const [session, setSession] = useState<ReplaySession | null>(null)
  const [note, setNote] = useState<string | null>(null)
  const [problem, setProblem] = useState<Error | null>(null)
  const held = useRef<ReplaySession | null>(null)
  const { mutate: closeOnLeaving, mutateAsync: closeFirst } = closing

  useEffect(
    () => () => {
      if (held.current) {
        closeOnLeaving(held.current.id)
      }
    },
    [closeOnLeaving],
  )

  const hold = (next: ReplaySession | null) => {
    held.current = next
    setSession(next)
  }

  const closeOlder = async () => {
    const older = held.current
    hold(null)
    setNote(null)
    if (older) {
      await closeFirst(older.id).catch(goneAlready)
      setNote(`The earlier replay of ${older.date}, ${older.underlying}, was closed first.`)
    }
  }

  const open = async ({ replay, spotKind, attached, plan }: OpenAsked) => {
    setProblem(null)
    try {
      await closeOlder()
      const opened = await opening.mutateAsync(replay)
      const { date, underlying } = replay
      hold({ id: opened.replay_id, grid: opened.grid, date, underlying, spotKind, attached, plan })
      if (opened.closed_replay_id) {
        setNote(ELSEWHERE)
      }
    } catch (error) {
      setProblem(error as Error)
      if (isMarketOpen(error as Error)) {
        await client.invalidateQueries({ queryKey: marketStatusKey })
      }
    }
  }

  return { session, note, problem, open, busy: opening.isPending || closing.isPending }
}
