import { type Ref, useMemo, useState } from 'react'
import { useInstruments } from '../api/queries/replay'
import type { Instrument, ReplayFill } from '../api/types/replay'
import { Choose, Text } from '../builder/fields'
import { MARKS_CAPTION, type Mark } from '../charts/fillMarks'
import { PriceChart, type PriceChartHandle } from '../charts/PriceChart'
import { instrumentName } from '../format/instrument'
import { istSeconds } from '../format/time'
import styles from '../styles/replay.module.css'
import { barsShown, chartBar } from './chartData'
import type { ChartChoice, Drawn } from './useChartFeed'
import { ReadFailure } from '../components/ReadFailure'

const SPOT = 'spot'
const TIMEFRAMES = [
  ['second', 'Per second'],
  ['1m', '1 minute bars'],
  ['3m', '3 minute bars'],
  ['5m', '5 minute bars'],
  ['15m', '15 minute bars'],
] as const

function SecurityPicker({
  date,
  chosen,
  onChosen,
}: {
  date: string
  chosen: Instrument | null
  onChosen: (security: Instrument | null) => void
}) {
  const [search, setSearch] = useState('')
  const found = useInstruments(search, date)
  const others = (found.data?.items ?? []).filter((each) => each.security_id !== chosen?.security_id)
  const offered = chosen ? [chosen, ...others] : others
  const options = offered.map((each) => [String(each.security_id), instrumentName(each)] as const)
  return (
    <>
      <Text label="Find a security" value={search} onChange={setSearch} />
      <ReadFailure what="The securities" query={found} />
      <Choose
        label="Chart of"
        value={chosen ? String(chosen.security_id) : SPOT}
        options={[[SPOT, "The underlying's spot"], ...options]}
        onChange={(id) => onChosen(offered.find((each) => String(each.security_id) === id) ?? null)}
      />
    </>
  )
}

function marksOf(fills: ReplayFill[], security: Instrument | null): Mark[] {
  const shown = security ? fills.filter((fill) => fill.security_id === security.security_id) : fills
  return shown.map(({ ts, side, leg, qty, reason }) => ({
    ts,
    side,
    text: `${istSeconds(ts)} ${side} ${qty}, leg ${leg}, ${reason}`,
  }))
}

function barsNote(source: string, shown: { partial: boolean; gapped: boolean }[]) {
  const flagged = shown.filter((bar) => bar.partial || bar.gapped).length
  const count = flagged > 0 ? `; ${flagged} of ${shown.length} partial or gapped` : ''
  return `${source} bars, each shown once closed${count}`
}

export function ChartPanel({
  handle,
  title,
  date,
  drawn,
  choice,
  position,
  fills,
  onChoice,
}: {
  handle: Ref<PriceChartHandle>
  title: string
  date: string
  drawn: Drawn
  choice: ChartChoice
  position: number
  fills: ReplayFill[]
  onChoice: (choice: ChartChoice) => void
}) {
  const shown = 'bars' in drawn ? barsShown(drawn.bars, drawn.timeframe, position) : null
  const closed = shown?.length
  const candles = useMemo(() => shown?.map(chartBar), [drawn, closed])
  const marks = useMemo(() => marksOf(fills, choice.security), [fills, choice.security])
  return (
    <section className={styles.panel} aria-label="Chart">
      <h2>Chart</h2>
      <p className={styles.note}>{MARKS_CAPTION}</p>
      <div className={styles.row}>
        <Choose
          label="Timeframe"
          value={choice.timeframe}
          options={TIMEFRAMES}
          onChange={(timeframe) => onChoice({ ...choice, timeframe })}
        />
        <SecurityPicker date={date} chosen={choice.security} onChosen={(security) => onChoice({ ...choice, security })} />
      </div>
      <PriceChart
        ref={handle}
        label={choice.security ? instrumentName(choice.security) : title}
        points={'points' in drawn ? drawn.points : undefined}
        bars={candles}
        marks={marks}
      />
      {'bars' in drawn && shown && <p className={styles.note}>{barsNote(drawn.source, shown)}</p>}
    </section>
  )
}
