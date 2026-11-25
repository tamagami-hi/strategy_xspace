import { useCallback, useEffect, useMemo, useRef, useState } from 'react'
import { readReplay, replayStreamPath } from '../api/queries/replay'
import { type StreamHandlers, openStream } from '../api/sse'
import type { ReplayGrid } from '../api/types/replay'
import { createCoalescer } from './coalescer'
import { type Frame, type ReplayView, type StreamEvent, applyEvents, holdChart, initialView, releaseChart, rewound } from './stream'

const KINDS = ['state', 'fill', 'event', 'gap', 'end', 'error'] as const

function handlersFor(push: (event: StreamEvent) => void): StreamHandlers {
  const entries = KINDS.map((kind) => [kind, (data: unknown) => push({ kind, data } as StreamEvent)])
  return Object.fromEntries(entries) as StreamHandlers
}

const UPDATE_GAP_MS = 334

export function useReplayStream(id: string, grid: ReplayGrid, onFrame: (frame: Frame) => void) {
  const [view, setView] = useState<ReplayView>(() => initialView(grid))
  const latest = useRef(view)
  const frameTaker = useRef(onFrame)
  useEffect(() => {
    frameTaker.current = onFrame
  })
  const commit = useCallback((next: ReplayView) => {
    latest.current = next
    setView(next)
  }, [])
  useEffect(() => {
    const coalescer = createCoalescer<StreamEvent>((events) => {
      const frame = applyEvents(latest.current, events)
      commit(frame.view)
      frameTaker.current(frame)
    }, UPDATE_GAP_MS)
    const lost = () => coalescer.push({ kind: 'lost' })
    const close = openStream(replayStreamPath(id), handlersFor(coalescer.push), { onFailure: lost })
    readReplay(id).then((data) => coalescer.push({ kind: 'seed', data }), lost)
    return () => {
      close()
      coalescer.stop()
    }
  }, [id, commit])
  const moves = useMemo(
    () => ({
      isPlaying: () => latest.current.state?.playing ?? false,
      position: () => latest.current.state?.ts ?? grid.first_ts,
      hold: () => commit(holdChart(latest.current)),
      release: (ts: number) => commit(releaseChart(latest.current, ts)),
      rewind: (ts: number) => commit(rewound(latest.current, ts)),
    }),
    [commit, grid.first_ts],
  )
  return { view, moves }
}

export type StreamMoves = ReturnType<typeof useReplayStream>['moves']
