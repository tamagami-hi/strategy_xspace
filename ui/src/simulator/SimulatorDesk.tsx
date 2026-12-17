import { useRef, useState } from 'react'
import { usePlaceOrder } from '../api/queries/book'
import type { OrderAsked, OrderFilled } from '../api/types/book'
import type { ReplayError, ReplayState } from '../api/types/replay'
import { Tabs } from '../components/Tabs'
import { Problems } from '../pages/admin/Problems'
import type { PickerDay } from '../replay/pickerDays'
import { replayStore } from '../replay/replayStore'
import { LOST_GRACE_MS } from '../replay/stream'
import { useKeys } from '../replay/useKeys'
import { useLasting } from '../replay/useLasting'
import { type ReplayMoves, useReplayMoves } from '../replay/useReplayMoves'
import type { ReplaySession } from '../replay/useReplaySession'
import { useReplayStream } from '../replay/useReplayStream'
import { useWorkTop } from '../replay/useWorkTop'
import styles from '../styles/simulator.module.css'
import layout from '../styles/simulatorDesk.module.css'
import { filledText } from './activity'
import { AnalysisSide } from './AnalysisSide'
import { ChainTab } from './ChainTab'
import { PositionsTab } from './PositionsTab'
import { TimeBar } from './TimeBar'

type LeftTab = 'chain' | 'positions'
const LEFT_TABS: readonly (readonly [LeftTab, string])[] = [
  ['chain', 'Option Chain'],
  ['positions', 'Positions'],
]

function useOrders(id: string) {
  const placing = usePlaceOrder()
  const [refused, setRefused] = useState<Error | null>(null)
  const [last, setLast] = useState<OrderFilled | null>(null)
  const flying = useRef(new Map<string, string>())
  const booked = (filled: OrderFilled) => {
    setLast(filled)
    replayStore.booked(id, filled.book)
  }
  const order = (asked: OrderAsked) => {
    setRefused(null)
    setLast(null)
    const same = JSON.stringify(asked)
    const key = flying.current.get(same) ?? crypto.randomUUID()
    flying.current.set(same, key)
    placing
      .mutateAsync({ id, order: { ...asked, key } })
      .then(booked, setRefused)
      .finally(() => flying.current.delete(same))
  }
  return { order, refused, last }
}

function useLeftOut() {
  const [left, setLeft] = useState<ReadonlySet<number>>(new Set())
  const leave = (leg: number, out: boolean) =>
    setLeft((held) => {
      const next = new Set(held)
      if (out) {
        next.add(leg)
      } else {
        next.delete(leg)
      }
      return next
    })
  return { left, leave }
}

interface DeskProps {
  session: ReplaySession
  days: readonly PickerDay[]
  onDay: (date: string) => void
}

interface ShownProps extends DeskProps {
  state: ReplayState
  moves: ReplayMoves
  error: ReplayError | null
  dropped: boolean
}

function DeskShown({ session, days, onDay, state, moves, error, dropped }: ShownProps) {
  const desk = useRef<HTMLDivElement>(null)
  const sides = useRef<HTMLDivElement>(null)
  useWorkTop(desk, sides)
  const { order, refused, last } = useOrders(session.id)
  const { left, leave } = useLeftOut()
  const [tab, setTab] = useState<LeftTab>('chain')
  const shown = (asked: OrderAsked) => order({ ...asked, ts: state.ts })
  return (
    <div ref={desk} className={layout.desk}>
      <TimeBar session={session} state={state} moves={moves} days={days} onDay={onDay} />
      <Problems error={moves.problem} />
      {error && (
        <p role="alert" className={styles.problem}>
          {error.message}
        </p>
      )}
      {dropped && (
        <p role="alert" className={styles.problem}>
          The stream dropped. The browser tries again by itself; if nothing moves, open the day again.
        </p>
      )}
      <div ref={sides} className={layout.sides}>
        <section className={`${layout.panel} ${layout.bookPanel}`} aria-label="Chain and positions">
          <Problems error={refused} />
          {last && (
            <p role="status" aria-label="The last fill" className={styles.note}>
              {filledText(last, session.underlying)}
            </p>
          )}
          {last?.price_warning && (
            <p role="note" aria-label="The fill’s price age" className={styles.warned}>
              Warning: {last.price_warning}
            </p>
          )}
          <Tabs label="The book" className={layout.filling} tabs={LEFT_TABS} chosen={tab} onChoose={setTab}>
            {tab === 'chain' ? (
              <ChainTab session={session} state={state} onOrder={shown} />
            ) : (
              <PositionsTab session={session} book={state.book ?? null} left={left} onLeave={leave} onOrder={shown} />
            )}
          </Tabs>
        </section>
        <AnalysisSide session={session} state={state} left={left} />
      </div>
    </div>
  )
}

export function SimulatorDesk({ session, days, onDay }: DeskProps) {
  const { id, grid } = session
  const { view, moves: stream } = useReplayStream(id, grid)
  const moves = useReplayMoves(id, grid, stream)
  useKeys(moves, grid.step_seconds ?? 1)
  const dropped = useLasting(view.lost, LOST_GRACE_MS)
  if (view.state === null) {
    return (
      <p role="status" aria-label="Opening the day" className={styles.opening}>
        Opening the day…
      </p>
    )
  }
  return <DeskShown session={session} days={days} onDay={onDay} state={view.state} moves={moves} error={view.error} dropped={dropped} />
}
