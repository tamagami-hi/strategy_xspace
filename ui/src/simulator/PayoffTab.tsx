import { useMemo } from 'react'
import type { ManualBook } from '../api/types/book'
import type { Payoff } from '../api/types/payoff'
import type { ReplayState } from '../api/types/replay'
import { useChartTheme } from '../charts/chartTheme'
import { PlotlyFigure } from '../charts/PlotlyFigure'
import { formatRupees } from '../format/rupees'
import { istSeconds } from '../format/time'
import { UNKNOWN, known } from '../format/unknown'
import { Problems } from '../pages/admin/Problems'
import { MarginLine } from '../replay/MarginLine'
import { toneOf } from '../replay/tone'
import { useReplayMargin } from '../replay/useReplayMargin'
import styles from '../styles/simulator.module.css'
import { GreeksFigures } from './GreeksFigures'
import { payoffFigure } from './payoffFigure'
import { type BookPayoff, fillsOf, includedMtm } from './useBookPayoff'

const PERCENT = 100
const UNPRICED = 'a leg’s price is unknown at this second'
const UNBOUNDED_RATIO = 'the profit or the loss is unlimited'
const NO_RATIO = 'it needs both a profit and a loss'
const NO_FIGURE = 'the server gave no figure'
export const NOTHING_PLACED = 'No leg placed yet: buy or sell on the Option Chain.'
export const NOTHING_INCLUDED = 'No leg is included in the payoff: tick one on Positions.'

interface FigureProps {
  label: string
  text: string
  tone?: string
  basis?: string
}

function Figure({ label, text, tone, basis }: FigureProps) {
  return (
    <div role="group" aria-label={label} className={styles.figure}>
      <span className={styles.label}>{label}</span>
      <strong data-tone={tone} data-unknown={text.startsWith(UNKNOWN)}>
        {text}
      </strong>
      {basis !== undefined && <small className={styles.muted}>{basis}</small>}
    </div>
  )
}

function why(payoff: Payoff, own: string | null = null) {
  return `${UNKNOWN}: ${own ?? payoff.unknown?.words ?? NO_FIGURE}`
}

function extreme(payoff: Payoff, paise: number | null, unbounded: boolean | null) {
  if (unbounded === true) {
    return 'Unlimited'
  }
  return paise === null ? why(payoff) : formatRupees(paise)
}

function breakevens(payoff: Payoff) {
  const points = payoff.breakevens_paise
  if (points === null) {
    return why(payoff)
  }
  return points.length === 0 ? 'none' : points.map(formatRupees).join(' · ')
}

function ratio(payoff: Payoff) {
  const { max_profit_paise: profit, max_loss_paise: loss } = payoff
  if (payoff.max_profit_unbounded === true || payoff.max_loss_unbounded === true) {
    return why(payoff, UNBOUNDED_RATIO)
  }
  if (profit === null || loss === null) {
    return why(payoff)
  }
  return profit > 0 && loss < 0 ? (Math.abs(loss) / profit).toFixed(2) : why(payoff, NO_RATIO)
}

function chance(payoff: Payoff) {
  return payoff.pop === null ? why(payoff, payoff.pop_unknown?.words ?? null) : `${(payoff.pop * PERCENT).toFixed(1)}%`
}

interface ShownProps {
  payoff: Payoff
  book: ManualBook
  spot: number | null
  timesLot: boolean
  onTimesLot: (timesLot: boolean) => void
}

function Shown({ payoff, book, spot, timesLot, onTimesLot }: ShownProps) {
  const theme = useChartTheme()
  const total = book.total_paise
  const mtm = includedMtm(book.legs, payoff)
  const figure = useMemo(() => payoffFigure(payoff, spot, mtm, theme), [payoff, spot, mtm, theme])
  return (
    <>
      <div className={styles.figures}>
        <Figure label="Total MTM" text={total === null ? `${UNKNOWN}: ${UNPRICED}` : formatRupees(total)} tone={toneOf(total)} />
        <Figure label="Max profit" text={extreme(payoff, payoff.max_profit_paise, payoff.max_profit_unbounded)} />
        <Figure label="Max loss" text={extreme(payoff, payoff.max_loss_paise, payoff.max_loss_unbounded)} />
        <Figure label="POP" text={chance(payoff)} basis={payoff.basis.pop} />
        <Figure label="Risk/reward" text={ratio(payoff)} />
        <Figure label="Breakevens" text={breakevens(payoff)} />
      </div>
      <GreeksFigures payoff={payoff} book={book.legs} timesLot={timesLot} onTimesLot={onTimesLot} />
      <PlotlyFigure label="Payoff at expiry and today" figure={figure} />
      <p className={styles.note}>
        Priced at {known(payoff.priced_ts, istSeconds)} IST{payoff.horizon !== null && `, to the ${payoff.horizon} expiry`}
        {payoff.t0_unknown.length > 0 && `; no T+0 line: ${[...new Set(payoff.t0_unknown.map((cause) => cause.words))].join('; ')}`}
      </p>
      {payoff.left_out.map(({ leg, why: reason }) => (
        <p key={leg} className={styles.note}>
          Leg {leg} is left out: {reason}.
        </p>
      ))}
    </>
  )
}

interface PayoffTabProps {
  id: string
  state: ReplayState
  payoff: BookPayoff
  timesLot: boolean
  onTimesLot: (timesLot: boolean) => void
}

export function PayoffTab({ id, state, payoff, timesLot, onTimesLot }: PayoffTabProps) {
  const book = state.book ?? null
  const margin = useReplayMargin(id, state.ts, fillsOf(book))
  const { read, placed, included } = payoff
  return (
    <div className={styles.tab}>
      <MarginLine read={margin} />
      {!placed || book === null ? (
        <p className={styles.note}>{NOTHING_PLACED}</p>
      ) : !included ? (
        <p className={styles.note}>{NOTHING_INCLUDED}</p>
      ) : (
        <>
          <Problems error={read.error} />
          {read.data === undefined ? (
            <p role="status" className={styles.note}>
              Reading the payoff…
            </p>
          ) : (
            <Shown payoff={read.data} book={book} spot={state.spot_paise} timesLot={timesLot} onTimesLot={onTimesLot} />
          )}
        </>
      )}
    </div>
  )
}
