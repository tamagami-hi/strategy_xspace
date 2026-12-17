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
import { PayoffFigure, tipOf } from './PayoffFigure'
import { payoffFigure } from './payoffFigure'
import { type BookPayoff, fillsOf, includedMtm } from './useBookPayoff'

const PERCENT = 100
const UNPRICED = 'a leg’s price is unknown at this second'
const UNBOUNDED_RATIO = 'the profit or the loss is unlimited'
const NO_RATIO = 'it needs both a profit and a loss'
const NO_FIGURE = 'the server gave no figure'
const WHOLE_BOOK = 'the whole book, every leg included or not, gross at LTP'
export const NOTHING_PLACED = 'No leg placed yet: buy or sell on the Option Chain.'
export const NOTHING_INCLUDED = 'No leg is included in the payoff: tick one on Positions.'

interface Reading {
  text: string
  cause: string | null
}

function read(text: string): Reading {
  return { text, cause: null }
}

function unread(payoff: Payoff, own: string | null = null): Reading {
  return { text: UNKNOWN, cause: own ?? payoff.unknown?.words ?? NO_FIGURE }
}

function extreme(payoff: Payoff, paise: number | null, unbounded: boolean | null) {
  if (unbounded === true) {
    return read('Unlimited')
  }
  return paise === null ? unread(payoff) : read(formatRupees(paise))
}

function breakevens(payoff: Payoff) {
  const points = payoff.breakevens_paise
  if (points === null) {
    return unread(payoff)
  }
  return read(points.length === 0 ? 'none' : points.map(formatRupees).join(' · '))
}

function ratio(payoff: Payoff) {
  if (payoff.risk_reward !== null) {
    return read(payoff.risk_reward.toFixed(2))
  }
  if (payoff.max_profit_unbounded === true || payoff.max_loss_unbounded === true) {
    return unread(payoff, UNBOUNDED_RATIO)
  }
  return payoff.max_profit_paise === null || payoff.max_loss_paise === null ? unread(payoff) : unread(payoff, NO_RATIO)
}

function chance(payoff: Payoff) {
  return payoff.pop === null ? unread(payoff, payoff.pop_unknown?.words ?? null) : read(`${(payoff.pop * PERCENT).toFixed(1)}%`)
}

function ReadFigure({ label, reading, basis = null }: { label: string; reading: Reading; basis?: string | null }) {
  return <PayoffFigure label={label} text={reading.text} tip={tipOf(reading.cause, basis)} />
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
        <PayoffFigure label="Total MTM" text={known(total, formatRupees)} tone={toneOf(total)} tip={tipOf(total === null ? UNPRICED : null, WHOLE_BOOK)} />
        <ReadFigure label="Max profit" reading={extreme(payoff, payoff.max_profit_paise, payoff.max_profit_unbounded)} />
        <ReadFigure label="Max loss" reading={extreme(payoff, payoff.max_loss_paise, payoff.max_loss_unbounded)} />
        <ReadFigure label="POP" reading={chance(payoff)} basis={payoff.basis.pop} />
        <ReadFigure label="Risk/reward" reading={ratio(payoff)} />
        <ReadFigure label="Breakevens" reading={breakevens(payoff)} />
      </div>
      <GreeksFigures payoff={payoff} timesLot={timesLot} onTimesLot={onTimesLot} />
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
