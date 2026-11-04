import { useCallback, useRef, useState } from 'react'
import { useReplayControl } from '../api/queries/replay'
import type { ReplayControl, ReplaySpeed } from '../api/types/replay'
import type { StreamMoves } from './useReplayStream'

const ONE_SECOND = 1

export function useReplayMoves(id: string, stream: StreamMoves, reload: (position: number) => Promise<void>) {
  const { mutateAsync } = useReplayControl()
  const [problem, setProblem] = useState<Error | null>(null)
  const pending = useRef<{ ts: number | null } | null>(null)
  const moving = useRef(false)

  const send = useCallback((control: ReplayControl) => mutateAsync({ id, control }), [id, mutateAsync])
  const tell = (control: ReplayControl) => {
    setProblem(null)
    send(control).catch(setProblem)
  }

  const settle = useCallback(
    async (wasPlaying: boolean) => {
      let position = stream.position()
      try {
        if (wasPlaying) {
          const paused = await send({ action: 'pause' })
          position = paused.state.ts ?? position
        }
        while (pending.current) {
          const { ts } = pending.current
          pending.current = null
          if (ts !== null) {
            await send({ action: 'seek', ts })
            stream.rewind(ts)
            position = ts
          }
          await reload(position)
        }
      } catch (error) {
        pending.current = null
        setProblem(error as Error)
      }
      return position
    },
    [reload, send, stream],
  )

  const move = useCallback(
    async (ts: number | null) => {
      pending.current = { ts: ts ?? pending.current?.ts ?? null }
      if (moving.current) {
        return
      }
      moving.current = true
      setProblem(null)
      const wasPlaying = stream.isPlaying()
      stream.hold()
      stream.release(await settle(wasPlaying))
      moving.current = false
      if (wasPlaying) {
        send({ action: 'play' }).catch(setProblem)
      }
    },
    [send, settle, stream],
  )

  const redraw = useCallback(() => move(null), [move])

  return {
    problem,
    redraw,
    seek: move,
    play: () => tell({ action: 'play' }),
    pause: () => tell({ action: 'pause' }),
    step: () => tell({ action: 'step', seconds: ONE_SECOND }),
    speed: (speed: ReplaySpeed) => tell({ action: 'speed', speed }),
  }
}
