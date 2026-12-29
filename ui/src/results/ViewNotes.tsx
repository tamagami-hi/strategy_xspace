import type { DayRow, DaysPage, Metrics, RunDetail } from '../api/types'
import { StandIns } from '../components/StandIns'
import { isStandIn, standInsIn } from '../format/standIns'
import styles from '../styles/results.module.css'
import { DaysNotRun } from './DaysNotRun'
import { GapCrosses } from './GapCrosses'
import { LeftOutCycles } from './LeftOutCycles'
import { AT_LAST_TRADE, LastTrades } from './LastTrades'
import { LostDays } from './LostDays'
import { BROKERAGE_FLOOR, EXCL_BROKERAGE, SLIPPAGE_UNSET, UNVERIFIED } from './Tiles'
import { Unverified } from './Unverified'
import { DTE_NOT_APPLIED } from './ViewName'

const SAID_ELSEWHERE = [UNVERIFIED, DTE_NOT_APPLIED]
const PLAIN: Record<string, string> = {
  [EXCL_BROKERAGE]: 'Brokerage is not in any figure',
  [BROKERAGE_FLOOR]: 'Some of the brokerage is not known, so the charges are at least, and the profit at most, what is shown',
  [SLIPPAGE_UNSET]: 'No slippage percentage is set',
  'Sharpe of P&L': 'No repo rate is taken off in the Sharpe ratio',
  'risk limits acted on P&L before the slippage percentage':
    'The stops and targets of the whole strategy acted before the slippage percentage was taken',
}
const ON_CANDLES = /^OHLC (\d+)m \(FYERS\): path (\w+), slippage (₹[\d.]+) per unit a fill, IV (.+); fills approximate \(no quotes\)$/
const PATHS: Record<string, string> = {
  adverse: 'the end of a candle worse for the open trade comes first',
  low_first: "the index's low comes before its high in every candle, so a call meets its low first and a put its high",
  high_first: "the index's high comes before its low in every candle, so a call meets its high first and a put its low",
}
const IVS: Record<string, string> = {
  fyers: "atm_iv is FYERS' own at each close",
  black76: 'atm_iv is ours at each close',
  black76_frames: 'atm_iv is ours at the open, both extremes and the close',
  'not read': 'atm_iv is not read',
}

function candlesText(label: string) {
  const [, minutes, path, slippage, iv] = ON_CANDLES.exec(label) ?? []
  if (minutes === undefined || PATHS[path] === undefined) {
    return null
  }
  return `Tested on ${minutes}-minute candles from FYERS, which hold no bid or ask, so every fill is approximate: ${PATHS[path]}, each fill is ${slippage} a unit worse, ${IVS[iv] ?? `IV ${iv}`}`
}

function noteOf(label: string) {
  return PLAIN[label] ?? candlesText(label) ?? label
}

export function costNotes(labels: string[]) {
  const own = labels.filter((label) => !SAID_ELSEWHERE.includes(label) && !label.endsWith(AT_LAST_TRADE) && !isStandIn(label))
  const said = own.map(noteOf)
  return said.length === 0 ? null : `${said.join('. ')}.`
}

export function ViewNotes({
  metrics,
  days,
  daily,
  detail,
  onOpenDays,
}: {
  metrics: Metrics
  days: DayRow[] | undefined
  daily: DaysPage | undefined
  detail: RunDetail
  onOpenDays: () => void
}) {
  const costs = costNotes(metrics.labels)
  return (
    <>
      <Unverified
        metrics={metrics}
        rows={detail.job?.progress?.charge_rows ?? []}
        lots={detail.job?.progress?.lot_size_rows ?? []}
      />
      <StandIns notes={standInsIn(metrics.labels)} isRun />
      <LostDays days={days} />
      <LastTrades days={days} />
      <DaysNotRun left={daily?.not_run} />
      <LeftOutCycles cycles={daily?.left_out_cycles} />
      <GapCrosses gaps={daily?.crosses_after_gaps} onOpen={onOpenDays} />
      {costs && <p className={styles.note}>{costs}</p>}
    </>
  )
}
