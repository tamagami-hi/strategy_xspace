import { useCallback, useRef, useState } from 'react'
import { useReplayControl } from '../api/queries/replay'
import type { ReplayControl, ReplayGrid, ReplaySpeed, ReplayState } from '../api/types/replay'
import type { StreamMoves } from './useReplayStream'

const SECOND_MS = 1000

interface Told {
  playing: boolean
}

export function useReplayMoves(id: string, grid: ReplayGrid, stream: StreamMoves) {
  const { mutateAsync } = useReplayControl()
  const [problem, setProblem] = useState<Error | null>(null)
  const pending = useRef<number | null>(null)
  const moving = useRef(false)
  const aim = useRef<number | null>(null)
  const goesOn = useRef(false)
  const told = useRef<Told | null>(null)
  const answered = useRef<ReplayState | null>(null)
  const line = useRef<Promise<unknown>>(Promise.resolve())

  const position = useCallback(() => {
    const [shown, answer] = [stream.state(), answered.current]
    const isBehind = answer !== null && (shown === null || shown.chain_version < answer.chain_version)
    return aim.current ?? (isBehind ? answer : shown)?.ts ?? grid.first_ts
  }, [grid.first_ts, stream])
  const isPlaying = useCallback(() => {
    const [shown, answer] = [stream.state(), answered.current]
    const hasMovedOn = answer === null || (shown !== null && shown.chain_version > answer.chain_version)
    return told.current?.playing ?? (hasMovedOn ? shown : answer)?.playing ?? false
  }, [stream])

  const send = useCallback(
    async (control: ReplayControl) => {
      const sent = line.current.then(() => mutateAsync({ id, control }))
      line.current = sent.catch(() => null)
      const { state } = await sent
      answered.current = state
    },
    [id, mutateAsync],
  )
  const setPlaying = useCallback(
    async (playing: boolean) => {
      const mine = { playing }
      told.current = mine
      try {
        await send({ action: playing ? 'play' : 'pause' })
      } catch (error) {
        setProblem(error as Error)
      }
      if (told.current === mine) {
        told.current = null
      }
    },
    [send],
  )
  const tell = (control: ReplayControl) => {
    setProblem(null)
    send(control).catch(setProblem)
  }
  const tellPlaying = (playing: boolean) => {
    goesOn.current = playing
    setProblem(null)
    void setPlaying(playing)
  }

  const settle = useCallback(async () => {
    try {
      if (goesOn.current) {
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
    aim.current = null
  }, [send, stream])

  const seek = useCallback(
    async (ts: number) => {
      pending.current = Math.min(Math.max(ts, grid.first_ts), grid.last_ts)
      aim.current = pending.current
      if (moving.current) {
        return
      }
      goesOn.current = isPlaying()
      moving.current = true
      setProblem(null)
      await settle()
      moving.current = false
      if (goesOn.current) {
        void setPlaying(true)
      }
    },
    [grid.first_ts, grid.last_ts, isPlaying, setPlaying, settle],
  )

  return {
    problem,
    seek,
    by: (seconds: number) => void seek(position() + seconds * SECOND_MS),
    toggle: () => tellPlaying(!(moving.current ? goesOn.current : isPlaying())),
    play: () => tellPlaying(true),
    pause: () => tellPlaying(false),
    step: () => tell({ action: 'step', seconds: grid.step_seconds ?? 1 }),
    speed: (speed: ReplaySpeed) => tell({ action: 'speed', speed }),
  }
}

export type ReplayMoves = ReturnType<typeof useReplayMoves>
