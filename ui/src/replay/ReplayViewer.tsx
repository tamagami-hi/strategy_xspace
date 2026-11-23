import { useEffect, useState } from 'react'
import { Problems } from '../pages/admin/Problems'
import styles from '../styles/replay.module.css'
import { ChainPanel } from './ChainPanel'
import { ChartPanel } from './ChartPanel'
import { Clock } from './Clock'
import { Controls } from './Controls'
import { DayEnd } from './DayEnd'
import { EventLog } from './EventLog'
import { Positions } from './Positions'
import { type ChartChoice, useChartFeed } from './useChartFeed'
import { useReplayMoves } from './useReplayMoves'
import type { ReplaySession } from './useReplaySession'
import { useReplayStream } from './useReplayStream'

const SPOT_LINE: ChartChoice = { security: null, timeframe: 'second' }

export function ReplayViewer({ session }: { session: ReplaySession }) {
  const { id, grid, date, underlying, attached, plan } = session
  const [choice, setChoice] = useState(SPOT_LINE)
  const feed = useChartFeed(session, choice)
  const { view, moves: streamMoves } = useReplayStream(id, grid, feed.takeFrame)
  const moves = useReplayMoves(id, streamMoves, feed.reload)
  const { redraw } = moves
  useEffect(() => {
    void redraw()
  }, [choice, redraw])
  const { state } = view
  const position = state?.ts ?? grid.first_ts
  return (
    <div className={styles.viewer}>
      <div className={styles.wide}>
        <div className={styles.strip}>
          <div className={styles.viewBar}>
            <p className={styles.view}>
              Watching {date}, {underlying}, {attached ? `with ${attached}` : 'without a strategy'}
            </p>
            <ChainPanel replay={id} version={state?.chain_version ?? null} ts={position} />
          </div>
          <Clock ts={position} state={state} />
          {view.error && (
            <p role="alert" className={styles.problem}>
              {view.error.message}
            </p>
          )}
          {view.lost && (
            <p role="alert" className={styles.problem}>
              The stream dropped. The browser tries again by itself; if nothing moves, open the day again.
            </p>
          )}
          <Problems error={moves.problem} />
        </div>
        {view.summary && <DayEnd summary={view.summary} unknown={view.unknown} />}
      </div>
      <div className={styles.main}>
        <ChartPanel
          handle={feed.handle}
          title={`${underlying} spot`}
          date={date}
          drawn={feed.drawn}
          choice={choice}
          position={position}
          fills={view.fills}
          onChoice={setChoice}
        />
        <Controls
          grid={grid}
          ts={position}
          playing={state?.playing ?? false}
          speed={state?.speed ?? null}
          onPlay={moves.play}
          onPause={moves.pause}
          onStep={moves.step}
          onSpeed={moves.speed}
          onSeek={moves.seek}
        />
      </div>
      <div className={styles.side}>
        {attached ? (
          <Positions positions={state?.positions ?? []} pnl={state?.pnl ?? null} fills={view.fills.length} plan={plan} />
        ) : (
          <p className={styles.panel}>No strategy is attached, so there are no positions or P&amp;L.</p>
        )}
        <section className={styles.panel} aria-label="The strategy's events">
          <h2>Events</h2>
          <EventLog fills={view.fills} events={view.events} crossed={view.crossed} />
        </section>
      </div>
    </div>
  )
}
