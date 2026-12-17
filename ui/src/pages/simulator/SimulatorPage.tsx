import { useSearch } from '@tanstack/react-router'
import { useState } from 'react'
import { useReplayControl } from '../../api/queries/replay'
import { useUnderlyings } from '../../api/queries/strategies'
import { Dialog } from '../../components/Dialog'
import { replayStore } from '../../replay/replayStore'
import { useDayChoice } from '../../replay/useDayChoice'
import { type ReplaySession, useReplaySession } from '../../replay/useReplaySession'
import { dayShift, sourceOn, within } from '../../simulator/days'
import { SimulatorDesk } from '../../simulator/SimulatorDesk'
import { SimulatorOpen, opening } from '../../simulator/SimulatorOpen'
import styles from '../../styles/simulator.module.css'
import { Problems } from '../admin/Problems'
import { PageHeader } from '../shell/PageHeader'

function watching(session: ReplaySession | null) {
  if (session === null) {
    return 'Trade a day by hand at its recorded prices'
  }
  const candles = session.source === 'candles' ? ', minute candles' : ''
  return `${session.date}, ${session.underlying}${candles}`
}

function useDayMoves(session: ReplaySession | null, open: ReturnType<typeof useReplaySession>['open']) {
  const catalogue = useUnderlyings()
  const entry = catalogue.data?.underlyings.find((each) => each.name === session?.underlying)
  const { days } = useDayChoice(entry, '', true)
  const control = useReplayControl()
  const [problem, setProblem] = useState<Error | null>(null)
  const go = async (date: string) => {
    const day = days.find((each) => each.date === date)
    if (session === null || day === undefined) {
      return
    }
    setProblem(null)
    const ts = (replayStore.kept()?.view.state?.ts ?? session.grid.first_ts) + dayShift(session.date, date)
    await open(opening(date, session.underlying, sourceOn(day, session.source ?? 'seconds') === 'candles'))
    const held = replayStore.kept()?.session
    if (held !== undefined && held.date === date) {
      await control.mutateAsync({ id: held.id, control: { action: 'seek', ts: within(held.grid, ts) } }).catch(setProblem)
    }
  }
  return { days, go, problem }
}

export function SimulatorPage() {
  const search = useSearch({ from: '/signed/simulator' })
  const replay = useReplaySession()
  const kept = replay.session
  const session = kept !== null && kept.attached === null ? kept : null
  const watched = session?.id ?? null
  const [choosing, setChoosing] = useState(false)
  const [choseFor, setChoseFor] = useState(watched)
  const [asked, setAsked] = useState<string | null>(null)
  const moves = useDayMoves(session, replay.open)
  if (choseFor !== watched) {
    setChoseFor(watched)
    setChoosing(false)
  }
  const onDay = (date: string) => {
    const legs = replayStore.kept()?.view.state?.book?.legs.length ?? 0
    if (legs > 0) {
      setAsked(date)
    } else {
      void moves.go(date)
    }
  }
  const change = session && (
    <button type="button" aria-expanded={choosing} onClick={() => setChoosing(!choosing)}>
      {choosing ? 'Keep this day' : 'Change the day'}
    </button>
  )
  return (
    <section className={styles.page} aria-label="Simulator" data-fills-window={session !== null}>
      <PageHeader title="Simulator" meta={<span>{watching(session)}</span>} actions={change} />
      <SimulatorOpen search={search} kept={kept} busy={replay.busy} open={session === null || choosing} onOpen={replay.open} />
      <Problems error={replay.problem ?? moves.problem} />
      {session && <SimulatorDesk key={session.id} session={session} days={moves.days} onDay={onDay} />}
      <Dialog
        alert
        title={`Open ${asked ?? ''}?`}
        open={asked !== null}
        onClose={() => setAsked(null)}
        actions={
          <>
            <button
              type="button"
              data-variant="primary"
              onClick={() => {
                const date = asked
                setAsked(null)
                if (date !== null) {
                  void moves.go(date)
                }
              }}
            >
              Open {asked}
            </button>
            <button type="button" onClick={() => setAsked(null)}>
              Stay on this day
            </button>
          </>
        }
      >
        <p>This day’s book goes with its replay. Export it first, on Positions, to keep it.</p>
      </Dialog>
    </section>
  )
}
