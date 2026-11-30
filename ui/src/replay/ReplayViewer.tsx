import { useEffect, useMemo, useRef, useState } from 'react'
import { Problems } from '../pages/admin/Problems'
import styles from '../styles/replay.module.css'
import afloat from '../styles/replayAfloat.module.css'
import panel from '../styles/replayPanel.module.css'
import { Dismissible, Notice, useDismissal, useFading } from './Afloat'
import { ChainPanel } from './ChainPanel'
import { ChartGrid } from './charts/ChartGrid'
import { type LayoutName, type PaneLook, remember, remembered } from './charts/layouts'
import { watchingText } from './DayBar'
import { DayEnd } from './DayEnd'
import { PnlCard, Slippage } from './PnlCard'
import { PositionList } from './PositionList'
import { Clock, Either, LayoutPicker } from './Strip'
import { Timeline } from './Timeline'
import { Transport } from './Transport'
import { useInstrumentsOf } from './useInstrumentsOf'
import { useKeys } from './useKeys'
import { useLasting } from './useLasting'
import { useReplayMoves } from './useReplayMoves'
import type { ReplaySession } from './useReplaySession'
import { replayStore, useKeptReplay } from './replayStore'
import { useReplayStream } from './useReplayStream'
import { useWorkTop } from './useWorkTop'
import { LOST_GRACE_MS, type ReplayView, reached } from './stream'

const NO_ROWS: never[] = []

function idsOf({ state, fills, events }: Pick<ReplayView, 'state' | 'fills' | 'events'>) {
  const ids = [
    ...(state?.positions ?? []).map((row) => row.security_id),
    ...(state?.closed ?? []).map((row) => row.security_id),
    ...fills.map((fill) => fill.security_id),
    ...events.flatMap((event) => (event.security_id === null ? [] : [event.security_id])),
  ]
  return [...new Set(ids)].toSorted((left, right) => left - right)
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
  const [shown, setShown] = useState<{ security: number; asked: number } | null>(null)
  useKeys(moves)
  const dropped = useLasting(view.lost, LOST_GRACE_MS)
  const [refusals, setRefusals] = useState(0)
  const ending = useDismissal(view.end !== null)
  useFading(note, () => replayStore.say(null))
  useFading(refusals === 0 ? null : refusals, () => setRefusals(0))
  const { state } = view
  const position = state?.ts ?? grid.first_ts
  const { fills, events, crossed, levels } = reached(view, position)
  const ids = idsOf({ state, fills, events })
  const instruments = useInstrumentsOf(useStable(ids, ids.join(' ')))
  const closed = useStable(state?.closed ?? NO_ROWS, JSON.stringify(state?.closed ?? NO_ROWS))
  return (
    <div className={styles.viewer} ref={root} data-panel={panelShown}>
      <div className={styles.strip} role="group" aria-label="The day watched">
        <Clock ts={position} state={state} />
        <p className={styles.view} title={watchingText(session)}>
          {watchingText(session)}
        </p>
        <button type="button" className={styles.change} aria-expanded={choosing} aria-controls={form} onClick={onChoosing}>
          <Either on={choosing} yes="Keep this day" no="Change the day" />
        </button>
        <div className={styles.tools}>
          <LayoutPicker layout={kept.layout} onLayout={kept.onLayout} />
          {session.chain && <ChainPanel replay={id} version={state?.chain_version ?? null} ts={position} />}
          <button type="button" aria-pressed={panelShown} onClick={() => setPanelShown(!panelShown)}>
            <Either on={panelShown} yes="Hide panel" no="Show panel" />
          </button>
          <FullScreen of={root} onRefused={(refused) => setRefusals((held) => (refused ? held + 1 : 0))} />
        </div>
      </div>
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
          <aside className={panel.side} aria-label="The strategy">
            <section className={panel.panel} aria-label="Positions and P&L">
              <h2>Positions and P&amp;L</h2>
              {attached ? (
                <>
                  <PnlCard pnl={state?.pnl ?? null} fills={fills.length} plan={plan} />
                  <PositionList
                    positions={state?.positions ?? NO_ROWS}
                    closed={closed}
                    fills={fills}
                    levels={levels}
                    position={position}
                    instruments={instruments}
                    onShow={(security) => setShown((held) => ({ security, asked: (held?.asked ?? 0) + 1 }))}
                  />
                  <Slippage pnl={state?.pnl ?? null} />
                </>
              ) : (
                <p className={panel.empty}>No strategy is attached, so there are no positions or P&amp;L.</p>
              )}
            </section>
            <section className={panel.panel} aria-label="The strategy's events">
              <h2>Events</h2>
              <Timeline
                fills={fills}
                events={events}
                crossed={crossed}
                closed={closed}
                instruments={instruments}
                onSeek={(ts) => void moves.seek(ts)}
              />
            </section>
          </aside>
        )}
      </div>
    </div>
  )
}
