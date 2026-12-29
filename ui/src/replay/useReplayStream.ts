import { useMemo } from 'react'
import { replayStore, useKeptReplay } from './replayStore'
import { initialView } from './stream'

const NOTHING_HEARD = initialView()

export function useReplayStream(id: string) {
  const { replay } = useKeptReplay()
  const view = replay?.session.id === id ? replay.view : NOTHING_HEARD
  const moves = useMemo(
    () => ({
      state: () => replayStore.kept()?.view.state ?? null,
      rewind: (ts: number) => replayStore.rewind(id, ts),
    }),
    [id],
  )
  return { view, moves }
}

export type StreamMoves = ReturnType<typeof useReplayStream>['moves']
