import type { ReactNode } from 'react'
import type { ClosedTrade, ReplayEvent, ReplayFill, ReplayGapEvent, ReplayState } from '../api/types/replay'
import panel from '../styles/replayPanel.module.css'
import type { LevelBook } from './levelBook'
import { MarginLine } from './MarginLine'
import { PnlCard, Slippage } from './PnlCard'
import { PositionList } from './PositionList'
import { Timeline } from './Timeline'
import type { InstrumentsOf } from './useInstrumentsOf'
import { useReplayMargin } from './useReplayMargin'

const NO_ROWS: never[] = []

export interface Reached {
  state: ReplayState | null
  position: number
  fills: readonly ReplayFill[]
  events: readonly ReplayEvent[]
  crossed: readonly ReplayGapEvent[]
  closed: readonly ClosedTrade[]
  levels: LevelBook
}

interface SidePanelProps {
  replay: string
  attached: boolean
  plan: string | null
  minutes: string | null
  reached: Reached
  instruments: InstrumentsOf
  onShow: (security: number) => void
  onSeek: (ts: number) => void
}

interface CardProps {
  label: string
  title: ReactNode
  minutes: string | null
  children: ReactNode
}

function Card({ label, title, minutes, children }: CardProps) {
  return (
    <section className={panel.card} aria-label={label}>
      <header className={panel.head}>
        <h2>{title}</h2>
      </header>
      {minutes && <p className={panel.minutes}>{minutes}</p>}
      {children}
    </section>
  )
}

function Positions({ replay, plan, reached, instruments, onShow }: Omit<SidePanelProps, 'attached' | 'onSeek' | 'minutes'>) {
  const { state, position, fills, closed, levels } = reached
  const margin = useReplayMargin(replay, position, fills.length)
  return (
    <div className={panel.body}>
      <PnlCard pnl={state?.pnl ?? null} fills={fills.length} plan={plan} />
      <MarginLine read={margin} />
      <PositionList
        positions={state?.positions ?? NO_ROWS}
        closed={closed}
        fills={fills}
        levels={levels}
        position={position}
        instruments={instruments}
        onShow={onShow}
      />
      <Slippage pnl={state?.pnl ?? null} />
    </div>
  )
}

export function SidePanel(props: SidePanelProps) {
  const { attached, minutes, reached, instruments, onSeek } = props
  return (
    <aside className={panel.side} aria-label="The strategy">
      <Card label="Positions and P&L" title="Positions and P&L" minutes={minutes}>
        {attached ? (
          <Positions {...props} />
        ) : (
          <div className={panel.body}>
            <p className={panel.empty}>No strategy is attached, so there are no positions or P&amp;L.</p>
          </div>
        )}
      </Card>
      <Card label="The strategy's events" title="Events" minutes={minutes}>
        <Timeline
          fills={reached.fills}
          events={reached.events}
          crossed={reached.crossed}
          closed={reached.closed}
          instruments={instruments}
          onSeek={onSeek}
        />
      </Card>
    </aside>
  )
}
