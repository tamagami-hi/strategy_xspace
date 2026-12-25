import type { DayRow, DteBasis, GapDay } from '../../api/types'
import type { Unknowns } from '../../api/types/unknowns'
import { CalendarHeatmap } from '../../charts/CalendarHeatmap'
import { Card } from '../../components/Card'
import { useKept } from '../../pages/shell/kept'
import tabs from '../../styles/runTabs.module.css'
import { DaysTab } from '../DaysTab'
import { EventsTab } from '../EventsTab'
import type { ViewCharts } from '../ChartCard'
import type { KeptDays } from '../tradeFilters'
import { UnknownDays } from '../Unknown'
import { PathsPart } from './PathsPart'
import { WholeTrades } from './WholeTrades'

const PARTS = [
  ['trades', 'Trades'],
  ['days', 'Days'],
  ['paths', 'Paths and exits'],
  ['events', 'Events'],
] as const

export type TradesPart = (typeof PARTS)[number][0]

export function partPlace(run: string) {
  return `run:${run}:trades:part`
}

export function TradesTab({
  run,
  view,
  from,
  to,
  days,
  dteBasis,
  gaps,
  unknown,
  charts,
  onKeep,
}: {
  run: string
  view: string
  from: string
  to: string
  days: DayRow[] | undefined
  dteBasis?: DteBasis
  gaps?: GapDay[] | null
  unknown?: Unknowns
  charts: ViewCharts
  onKeep: ((kept: KeptDays) => void) | null
}) {
  const [part, setPart] = useKept<TradesPart>(partPlace(run), 'trades')
  return (
    <>
      <div role="group" aria-label="What to list" className={tabs.switch}>
        {PARTS.map(([value, label]) => (
          <button key={value} type="button" aria-pressed={part === value} onClick={() => setPart(value)}>
            {label}
          </button>
        ))}
      </div>
      {part === 'trades' && (
        <WholeTrades key={view} run={run} view={view} from={from} to={to} days={days ?? []} onKeep={onKeep} trial={charts.trial} />
      )}
      {part === 'days' && (
        <>
          {days && (
            <Card title="Calendar" description="Each day's net profit on its week and weekday.">
              <CalendarHeatmap days={days} />
              <UnknownDays days={days} unknown={unknown} />
            </Card>
          )}
          <DaysTab run={run} view={view} days={days} dteBasis={dteBasis} gaps={gaps} unknown={unknown} />
        </>
      )}
      {part === 'paths' && <PathsPart charts={charts} />}
      {part === 'events' && <EventsTab run={run} trial={charts.trial} />}
    </>
  )
}
