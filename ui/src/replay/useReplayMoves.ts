import { useCallback, useRef, useState } from 'react'
import { useReplayControl } from '../api/queries/replay'
import type { ReplayControl, ReplayGrid, ReplaySpeed } from '../api/types/replay'
import type { StreamMoves } from './useReplayStream'

const ONE_SECOND = 1
const SECOND_MS = 1000

export function useReplayMoves(id: string, grid: ReplayGrid, stream: StreamMoves) {
  const { mutateAsync } = useReplayControl()
  const [problem, setProblem] = useState<Error | null>(null)
  const pending = useRef<number | null>(null)
  const moving = useRef(false)
  const target = useRef<number | null>(null)

  const send = useCallback((control: ReplayControl) => mutateAsync({ id, control }), [id, mutateAsync])
  const tell = (control: ReplayControl) => {
    target.current = null
    setProblem(null)
    send(control).catch(setProblem)
  }

  const settle = useCallback(
    async (wasPlaying: boolean) => {
      try {
        if (wasPlaying) {
          await send({ action: 'pause' })
        }
        while (pending.current !== null) {
          const ts = pending.current
          pending.current = null
          await send({ action: 'seek', ts })
          stream.rewind(ts)
        }
      } catch (error) {
        pending.current = null
        setProblem(error as Error)
      }
    },
    [send, stream],
  )

  const seek = useCallback(
    async (ts: number) => {
      pending.current = Math.min(Math.max(ts, grid.first_ts), grid.last_ts)
      target.current = pending.current
      if (moving.current) {
        return
      }
      moving.current = true
      setProblem(null)
      const wasPlaying = stream.isPlaying()
      await settle(wasPlaying)
      moving.current = false
      if (wasPlaying) {
        target.current = null
        send({ action: 'play' }).catch(setProblem)
      }
    },
    [grid.first_ts, grid.last_ts, send, settle, stream],
  )

  return {
    problem,
    seek,
    by: (seconds: number) => void seek((target.current ?? stream.position()) + seconds * SECOND_MS),
    toggle: () => tell({ action: stream.isPlaying() ? 'pause' : 'play' }),
    play: () => tell({ action: 'play' }),
    pause: () => tell({ action: 'pause' }),
    step: () => tell({ action: 'step', seconds: ONE_SECOND }),
    speed: (speed: ReplaySpeed) => tell({ action: 'speed', speed }),
  }
}

export type ReplayMoves = ReturnType<typeof useReplayMoves>
