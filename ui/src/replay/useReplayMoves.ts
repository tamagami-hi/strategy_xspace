import { useCallback, useRef, useState } from 'react'
import { useReplayControl } from '../api/queries/replay'
import type { ReplayControl, ReplayGrid, ReplaySpeed, ReplayState } from '../api/types/replay'
import type { StreamMoves } from './useReplayStream'

const SECOND_MS = 1000

interface Aim {
  ts: number
  leftAt?: ReplayState | null
}

export function useReplayMoves(id: string, grid: ReplayGrid, stream: StreamMoves) {
  const { mutateAsync } = useReplayControl()
  const [problem, setProblem] = useState<Error | null>(null)
  const pending = useRef<number | null>(null)
  const moving = useRef(false)
  const target = useRef<Aim | null>(null)

  const aimed = useCallback(() => {
    const leftAt = target.current?.leftAt
    if (leftAt !== undefined && leftAt !== stream.state()) {
      target.current = null
    }
    return target.current
  }, [stream])
  const letGo = useCallback(() => {
    const aim = aimed()
    if (aim !== null && aim.leftAt === undefined) {
      target.current = { ts: aim.ts, leftAt: stream.state() }
    }
  }, [aimed, stream])

  const send = useCallback((control: ReplayControl) => mutateAsync({ id, control }), [id, mutateAsync])
  const tell = (control: ReplayControl) => {
    letGo()
    setProblem(null)
    send(control).catch(setProblem)
  }

  const settle = useCallback(
    async (wasPlaying: boolean) => {
      let answered: Aim | null = null
      try {
        if (wasPlaying) {
          await send({ action: 'pause' })
        }
        while (pending.current !== null) {
          const ts = pending.current
          pending.current = null
          await send({ action: 'seek', ts })
          stream.rewind(ts)
          answered = { ts }
        }
      } catch (error) {
        pending.current = null
        target.current = answered
        setProblem(error as Error)
      }
    },
    [send, stream],
  )

  const seek = useCallback(
    async (ts: number) => {
      pending.current = Math.min(Math.max(ts, grid.first_ts), grid.last_ts)
      target.current = { ts: pending.current }
      if (moving.current) {
        return
      }
      moving.current = true
      setProblem(null)
      const wasPlaying = stream.isPlaying()
      await settle(wasPlaying)
      moving.current = false
      if (wasPlaying) {
        letGo()
        send({ action: 'play' }).catch(setProblem)
      }
    },
    [grid.first_ts, grid.last_ts, letGo, send, settle, stream],
  )

  return {
    problem,
    seek,
    by: (seconds: number) => void seek((aimed()?.ts ?? stream.position()) + seconds * SECOND_MS),
    toggle: () => tell({ action: stream.isPlaying() ? 'pause' : 'play' }),
    play: () => tell({ action: 'play' }),
    pause: () => tell({ action: 'pause' }),
    step: () => tell({ action: 'step', seconds: grid.step_seconds ?? 1 }),
    speed: (speed: ReplaySpeed) => tell({ action: 'speed', speed }),
  }
}

export type ReplayMoves = ReturnType<typeof useReplayMoves>
