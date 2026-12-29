import { useMemo } from 'react'
import type { ReplayGrid } from '../api/types/replay'
import { replayStore, useKeptReplay } from './replayStore'
import { initialView } from './stream'

const NOTHING_HEARD = initialView()

export function useReplayStream(id: string, grid: ReplayGrid) {
  const { replay } = useKeptReplay()
  const view = replay?.session.id === id ? replay.view : NOTHING_HEARD
  const moves = useMemo(
    () => ({
      state: () => replayStore.kept()?.view.state ?? null,
      isPlaying: () => replayStore.kept()?.view.state?.playing ?? false,
      position: () => replayStore.kept()?.view.state?.ts ?? grid.first_ts,
      rewind: (ts: number) => replayStore.rewind(id, ts),
    }),
    [id, grid.first_ts],
  )
  return { view, moves }
}

export type StreamMoves = ReturnType<typeof useReplayStream>['moves']
