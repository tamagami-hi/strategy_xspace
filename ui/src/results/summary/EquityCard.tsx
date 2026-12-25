import { useMemo, useState } from 'react'
import { useEquity, useEveryFill, useWholeEquity } from '../../api/queries/results'
import type { DayRow, Metrics } from '../../api/types'
import { RUPEES, percentOfCapital } from '../../charts/curveUnit'
import { EquityChart, type Fall } from '../../charts/EquityChart'
import { MARKS_CAPTION } from '../../charts/fillMarks'
import { Card } from '../../components/Card'
import { ReadFailure, failedFirst } from '../../components/ReadFailure'
import { countText, partOf } from '../../format/counts'
import { useKept } from '../../pages/shell/kept'
import { IndicatorPicker } from '../../replay/charts/IndicatorPicker'
import type { IndicatorKey } from '../../replay/charts/indicatorLines'
import tabs from '../../styles/runTabs.module.css'
import { ThinnedNote } from '../ThinnedNote'
import { CurveStops } from '../Unknown'
import type { TileBasis } from '../tileViews'
import { type ProfitUnit, useProfitUnit } from './profitUnit'
import { wholeRupees } from './words'

const EQUITY_INDICATORS: readonly IndicatorKey[] = ['ladder']
const NO_INDICATORS: readonly IndicatorKey[] = []
const ALWAYS_AVAILABLE = {}
const UNITS: readonly (readonly [unit: ProfitUnit, sign: string, name: string])[] = [
  ['rupees', '₹', 'Rupees'],
  ['percent', '%', 'Percent of the capital'],
]
const IN_RUPEES = 'The running total in rupees.'
const NO_CAPITAL = 'This run was set up without a capital, so there is no percentage of it.'
const THE_FALL = 'The shaded part is the biggest fall and the climb back.'

function fallOf(metrics: Metrics | undefined, days: DayRow[] | undefined): Fall | null {
  const episode = metrics?.max_drawdown.episode
  if (!episode?.trough) {
    return null
  }
  const from = episode.start ?? days?.at(0)?.date
  const to = episode.recovery ?? days?.at(-1)?.date
  return from && to ? { from, to } : null
}

function totalText(unit: ProfitUnit, capitalPaise: number | null) {
  if (capitalPaise === null) {
    return `${IN_RUPEES} ${NO_CAPITAL}`
  }
  return unit === 'percent' ? `The running total as a percentage of the capital, ${wholeRupees(capitalPaise)}.` : IN_RUPEES
}

function UnitSwitch({ unit, onUnit }: { unit: ProfitUnit; onUnit: (unit: ProfitUnit) => void }) {
  return (
    <div role="group" aria-label="Show the profit in" className={tabs.switch}>
      {UNITS.map(([value, sign, name]) => (
        <button key={value} type="button" aria-label={name} title={name} aria-pressed={unit === value} onClick={() => onUnit(value)}>
          {sign}
        </button>
      ))}
    </div>
  )
}

function useMarkedFills(run: string) {
  const query = useEveryFill(run)
  const read = query.data?.items.length ?? 0
  const total = query.data?.total ?? read
  const failed = query.isFetchNextPageError ? query.error : null
  const reading = query.hasNextPage && !query.isError
  const marked = `Marked from the first ${partOf(read, total, 'fills')}`
  const missing = failed ? `${marked}; the rest could not be read: ${failed.message}` : total > read ? marked : null
  return {
    query,
    failed,
    note: reading ? null : missing,
    reading: reading ? `Reading the fills: ${countText(read)} of ${countText(total)} so far` : null,
    fills: reading ? undefined : query.data?.items,
  }
}

export function EquityCard({
  run,
  view,
  days,
  metrics,
  basis,
}: {
  run: string
  view: string
  days: DayRow[] | undefined
  metrics: Metrics | undefined
  basis: TileBasis
}) {
  const { capitalPaise, unknown } = basis
  const equity = useEquity(run, view, true)
  const { query, failed, note, reading, fills } = useMarkedFills(run)
  const [indicators, setIndicators] = useKept<IndicatorKey[]>(`run:${run}:equity:indicators`, [])
  const [chosen, setChosen] = useProfitUnit()
  const [every, setEvery] = useState(false)
  const whole = useWholeEquity(run, view, equity.data?.thinned !== undefined && (every || indicators.length > 0))
  const curve = whole.data ?? equity.data
  const drawn = curve?.thinned ? NO_INDICATORS : indicators
  const unit = useMemo(
    () => (chosen === 'percent' && capitalPaise !== null ? percentOfCapital(capitalPaise) : RUPEES),
    [chosen, capitalPaise],
  )
  const [fall, setFall] = useState<Fall | null>(null)
  const next = fallOf(metrics, days)
  if (next?.from !== fall?.from || next?.to !== fall?.to) {
    setFall(next)
  }
  const said = [totalText(chosen, capitalPaise), next && THE_FALL, `${MARKS_CAPTION}.`].filter((part) => part !== null)
  return (
    <Card
      title="Profit so far, day by day"
      beside
      description={said.join(' ')}
      actions={
        <>
          {capitalPaise !== null && <UnitSwitch unit={chosen} onUnit={setChosen} />}
          <IndicatorPicker offered={EQUITY_INDICATORS} chosen={indicators} unavailable={ALWAYS_AVAILABLE} onChosen={setIndicators} atEnd />
        </>
      }
    >
      <ReadFailure what="The equity curve" query={equity} />
      <ReadFailure what="Every point of the equity curve" query={whole} />
      {!failed && <ReadFailure what="The fills" query={query} />}
      {!failedFirst(equity) && (
        <EquityChart curve={curve} fills={fills} days={days} indicators={drawn} fall={fall} unit={unit} note={note} reading={reading} />
      )}
      <ThinnedNote curve={curve} reading={whole.isFetching} onEvery={() => setEvery(true)} />
      <CurveStops curve={curve} unknown={unknown} />
    </Card>
  )
}
