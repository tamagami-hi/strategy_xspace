import { useSyncExternalStore } from 'react'
import { sendJson } from '../api/client'
import type { ManualBook } from '../api/types/book'
import { readReplay, replayStreamPath } from '../api/queries/replay'
import { type StreamHandlers, openStream } from '../api/sse'
import { whenForgotten, whenSigningOut } from '../pages/shell/kept'
import type { BegunWhatIf } from '../whatif/begun'
import type { ChartSource } from './charts/source'
import { createCoalescer } from './coalescer'
import { type ReplayView, type StreamEvent, applyEvents, initialView, rewound } from './stream'
import type { ReplaySession } from './useReplaySession'

const KINDS = ['state', 'fill', 'event', 'gap', 'levels', 'history', 'end', 'error'] as const
const UPDATE_GAP_MS = 334
const REPLAYS = '/api/v1/replays'

export interface KeptReplay {
  session: ReplaySession
  view: ReplayView
  sources: Readonly<Record<number, ChartSource>>
  first: readonly ChartSource[] | null
  panel: boolean
}

interface Held {
  replay: KeptReplay | null
  note: string | null
  opening: boolean
}

let held: Held = { replay: null, note: null, opening: false }
let stop: (() => void) | null = null
const listeners = new Set<() => void>()

function handlersFor(push: (event: StreamEvent) => void): StreamHandlers {
  const entries = KINDS.map((kind) => [kind, (data: unknown) => push({ kind, data } as StreamEvent)])
  return Object.fromEntries(entries) as StreamHandlers
}

function told(next: Held) {
  held = next
  for (const listener of listeners) {
    listener()
  }
}

function changed(id: string, change: (replay: KeptReplay) => KeptReplay) {
  const { replay } = held
  if (replay !== null && replay.session.id === id) {
    told({ ...held, replay: change(replay) })
  }
}

function listen(listener: () => void) {
  listeners.add(listener)
  return () => {
    listeners.delete(listener)
  }
}

function watch(session: ReplaySession) {
  const { id } = session
  const coalescer = createCoalescer<StreamEvent>(
    (events) => changed(id, (replay) => ({ ...replay, view: applyEvents(replay.view, events) })),
    UPDATE_GAP_MS,
  )
  const lost = () => coalescer.push({ kind: 'lost' })
  const close = openStream(replayStreamPath(id), handlersFor(coalescer.push), { onFailure: lost })
  readReplay(id).then((data) => coalescer.push({ kind: 'seed', data }), lost)
  return () => {
    close()
    coalescer.stop()
  }
}

export const replayStore = {
  kept: () => held.replay,
  note: () => held.note,
  hold(session: ReplaySession, note: string | null) {
    replayStore.drop()
    told({ replay: { session, view: initialView(), sources: {}, first: null, panel: session.attached !== null }, note, opening: false })
    stop = watch(session)
  },
  drop(): ReplaySession | null {
    const was = held.replay?.session ?? null
    stop?.()
    stop = null
    told({ ...held, replay: null, note: null })
    return was
  },
  say(note: string | null) {
    told({ ...held, note })
  },
  rewind(id: string, ts: number) {
    changed(id, (replay) => ({ ...replay, view: rewound(replay.view, ts) }))
  },
  choose(id: string, at: number, source: ChartSource) {
    changed(id, (replay) => ({ ...replay, sources: { ...replay.sources, [at]: source } }))
  },
  opening: () => held.opening,
  open(opening: boolean) {
    told({ ...held, opening })
  },
  takeFirst(id: string, first: readonly ChartSource[]) {
    changed(id, (replay) => ({ ...replay, first }))
  },
  begin(id: string, whatIf: BegunWhatIf) {
    changed(id, (replay) => ({ ...replay, session: { ...replay.session, whatIf } }))
  },
  end(id: string) {
    changed(id, (replay) => ({ ...replay, session: { ...replay.session, live: { what_if: null, ...replay.session.live, snapshot: true } } }))
  },
  showPanel(id: string, panel: boolean) {
    changed(id, (replay) => ({ ...replay, panel }))
  },
  booked(id: string, book: ManualBook) {
    changed(id, (replay) => {
      const { state } = replay.view
      return state === null ? replay : { ...replay, view: { ...replay.view, state: { ...state, book } } }
    })
  },
}

export function useKeptReplay() {
  return useSyncExternalStore(listen, () => held)
}

whenForgotten(() => {
  replayStore.drop()
  replayStore.open(false)
})

whenSigningOut(async (csrf) => {
  const was = replayStore.drop()
  if (was !== null) {
    await sendJson<void>('DELETE', `${REPLAYS}/${was.id}`, csrf).catch(() => undefined)
  }
})
