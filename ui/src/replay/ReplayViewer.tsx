import { useEffect, useMemo, useRef, useState } from 'react'
import { Problems } from '../pages/admin/Problems'
import styles from '../styles/replay.module.css'
import afloat from '../styles/replayAfloat.module.css'
import { Dismissible, Notice, useDismissal, useFading } from './Afloat'
import { ChainPanel } from './ChainPanel'
import { ChartGrid } from './charts/ChartGrid'
import { type LayoutName, type PaneLook, remember, remembered } from './charts/layouts'
import { watchingText } from './DayBar'
import { minuteDataOf } from './minuteData'
import { DayEnd } from './DayEnd'
import { Clock, Either, LayoutPicker } from './Strip'
import { Transport } from './Transport'
import { SidePanel } from './SidePanel'
import { instrumentsOf } from './instrumentsOf'
import { useKeys } from './useKeys'
import { useLasting } from './useLasting'
import { useReplayMoves } from './useReplayMoves'
import type { ReplaySession } from './useReplaySession'
import { replayStore, useKeptReplay } from './replayStore'
import { useReplayStream } from './useReplayStream'
import { useWorkTop } from './useWorkTop'
import { WhatIfLink } from '../whatif/WhatIfLink'
import { LOST_GRACE_MS, type ReplayView, reached } from './stream'

const NO_ROWS: never[] = []

function keysOf({ state, fills, events }: Pick<ReplayView, 'state' | 'fills' | 'events'>) {
  const keys = [
    ...(state?.positions ?? []).map((row) => row.key),
    ...(state?.closed ?? []).map((row) => row.key),
    ...fills.map((fill) => fill.key),
    ...events.flatMap((event) => (event.key === null ? [] : [event.key])),
  ]
  return [...new Set(keys)].toSorted()
}

function useStable<Value>(value: Value, key: string) {
  return useMemo(() => value, [key])
}

function useKept() {
  const [kept, setKept] = useState(remembered)
  useEffect(() => remember(kept), [kept])
  return {
    ...kept,
    onLayout: (layout: LayoutName) => setKept((held) => ({ ...held, layout })),
    onLooks: (looks: PaneLook[]) => setKept((held) => ({ ...held, looks })),
  }
}

function FullScreen({ of, onRefused }: { of: React.RefObject<HTMLDivElement | null>; onRefused: (refused: boolean) => void }) {
  if (!document.fullscreenEnabled) {
    return null
  }
  const toggle = () => {
    const asked = document.fullscreenElement ? document.exitFullscreen() : of.current?.requestFullscreen()
    asked?.then(
      () => onRefused(false),
      () => onRefused(true),
    )
  }
  return (
    <button type="button" onClick={toggle}>
      Full screen
    </button>
  )
}

interface ViewerProps {
  session: ReplaySession
  choosing: boolean
  form: string
  onChoosing: () => void
}

export function ReplayViewer({ session, choosing, form, onChoosing }: ViewerProps) {
  const { id, grid, attached, plan } = session
  const root = useRef<HTMLDivElement>(null)
  const work = useRef<HTMLDivElement>(null)
  const play = useRef<HTMLButtonElement>(null)
  useWorkTop(root, work)
  const { view, moves: stream } = useReplayStream(id, grid)
  const moves = useReplayMoves(id, grid, stream)
  const kept = useKept()
  const { replay: held, note } = useKeptReplay()
  const panelShown = held?.session.id === id ? held.panel : attached !== null
  const setPanelShown = (shown: boolean) => replayStore.showPanel(id, shown)
  const [shown, setShown] = useState<{ key: string; asked: number } | null>(null)
  useKeys(moves, grid.step_seconds ?? 1)
  const dropped = useLasting(view.lost, LOST_GRACE_MS)
  const [refusals, setRefusals] = useState(0)
  const ending = useDismissal(view.end !== null)
  useFading(note, () => replayStore.say(null))
  useFading(refusals === 0 ? null : refusals, () => setRefusals(0))
  const { state } = view
  const position = state?.ts ?? grid.first_ts
  const { fills, events, crossed, levels } = reached(view, position)
  const keys = keysOf({ state, fills, events })
  const joined = keys.join(' ')
  const instruments = useMemo(() => instrumentsOf(keys), [joined])
  const closed = useStable(state?.closed ?? NO_ROWS, JSON.stringify(state?.closed ?? NO_ROWS))
  return (
    <div className={styles.viewer} ref={root} data-panel={panelShown}>
      <div className={styles.strip} role="group" aria-label="The day watched">
        <Clock ts={position} state={state} noSpot={session.noSpot ?? null} />
        <p className={styles.view} title={watchingText(session)}>
          {watchingText(session)}
        </p>
        <button type="button" className={styles.change} aria-expanded={choosing} aria-controls={form} onClick={onChoosing}>
          <Either on={choosing} yes="Keep this day" no="Change the day" />
        </button>
        <div className={styles.tools}>
          <WhatIfLink session={session} position={position} />
          <LayoutPicker layout={kept.layout} onLayout={kept.onLayout} />
          {(session.chain || session.noChain) && (
            <ChainPanel replay={id} version={state?.chain_version ?? null} ts={position} noChain={session.noChain ?? null} />
          )}
          <button type="button" aria-pressed={panelShown} onClick={() => setPanelShown(!panelShown)}>
            <Either on={panelShown} yes="Hide panel" no="Show panel" />
          </button>
          <FullScreen of={root} onRefused={(refused) => setRefusals((held) => (refused ? held + 1 : 0))} />
        </div>
      </div>
      {session.sharePrices && <p className={styles.view}>{session.sharePrices}</p>}
      <div ref={work} className={styles.work}>
        <div className={styles.main}>
          <div className={styles.charts}>
            <ChartGrid
              session={session}
              state={state}
              fills={fills}
              levels={levels}
              instruments={instruments}
              layout={kept.layout}
              looks={kept.looks}
              shown={shown}
              onLooks={kept.onLooks}
            />
            <div className={afloat.afloat}>
              {view.end && ending.open && (
                <Dismissible name="the end of the day" after={play} onDismiss={ending.dismiss}>
                  <DayEnd end={view.end} />
                </Dismissible>
              )}
              {note && <Notice name="the notice" text={note} after={play} onDismiss={() => replayStore.say(null)} />}
              {refusals > 0 && (
                <Notice name="the refusal" text="The browser did not allow full screen" after={play} onDismiss={() => setRefusals(0)} />
              )}
              {view.error && (
                <p role="alert" className={styles.problem}>
                  {view.error.message}
                </p>
              )}
              {dropped && (
                <p role="alert" className={styles.problem}>
                  The stream dropped. The browser tries again by itself; if nothing moves, open the day again.
                </p>
              )}
              <Problems error={moves.problem} />
            </div>
          </div>
          <Transport grid={grid} state={state} fills={fills} moves={moves} playRef={play} />
        </div>
        {panelShown && (
          <SidePanel
            replay={id}
            attached={attached !== null}
            plan={plan}
            minutes={minuteDataOf(session)}
            reached={{ state, position, fills, events, crossed, closed, levels }}
            instruments={instruments}
            onShow={(key) => setShown((held) => ({ key, asked: (held?.asked ?? 0) + 1 }))}
            onSeek={(ts) => void moves.seek(ts)}
          />
        )}
      </div>
    </div>
  )
}
