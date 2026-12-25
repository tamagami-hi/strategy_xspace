import { render, screen, within } from '@testing-library/react'
import { describe, expect, it } from 'vitest'
import type { ReplayEnd } from '../../src/api/types/replay'
import { DayEnd } from '../../src/replay/DayEnd'
import { CHARGES, LOT } from '../support/standIns'

function figure(name: string) {
  return within(screen.getByRole('group', { name })).getByText(/₹|unknown|^\d+$/)
}

function ended() {
  return screen.getByRole('status', { name: 'End of the day' })
}

const NOTHING = {
  net_pnl: { value: 0, n: 1, unit: 'paise' },
  gross_pnl: { value: 0, n: 1, unit: 'paise' },
  charges: { value: 0, n: 0, unit: 'paise' },
  trades: { value: 0, n: 0, unit: 'count' },
  labels: ['excl. brokerage'],
}

const DAY = '2026-10-26'
const LATER = '2026-10-30'
const TRADED = { net_pnl_paise: 312_345, gross_pnl_paise: 330_400, charges_paise: 18_055, trades: 4 }

function leftOut(left_out_by: ReplayEnd['left_out_by']): ReplayEnd {
  return { summary: NOTHING, traded: TRADED, left_out_by }
}

describe('DayEnd', () => {
  it('tones the net and gross P&L by their sign, and never the charges or an unknown', () => {
    render(
      <DayEnd
        end={{
          summary: {
            net_pnl: { value: -12_345, n: 1, unit: 'paise' },
            gross_pnl: { value: 45_600, n: 1, unit: 'paise' },
            charges: { value: 6_203, n: 1, unit: 'paise' },
            trades: { value: 2, n: 2, unit: 'count' },
            labels: [],
          },
        }}
      />,
    )
    expect(figure('Net P&L')).toHaveAttribute('data-tone', 'loss')
    expect(figure('Gross P&L')).toHaveAttribute('data-tone', 'gain')
    expect(figure('Charges')).not.toHaveAttribute('data-tone')
    expect(figure('Trades')).not.toHaveAttribute('data-tone')
  })

  it('says what the day left out for an exit with no price, and nothing where it left none', () => {
    const said = '1 position left out: an exit had no price'
    const { rerender } = render(<DayEnd end={{ summary: { ...NOTHING, labels: ['excl. brokerage', said] } }} />)
    expect(ended()).toHaveTextContent(said)
    rerender(<DayEnd end={{ summary: NOTHING }} />)
    expect(ended()).not.toHaveTextContent('left out')
  })

  it('names the lot size and the charges that stood in for the day', () => {
    render(<DayEnd end={{ summary: { ...NOTHING, labels: ['excl. brokerage', LOT, CHARGES] } }} />)
    const note = within(ended()).getByRole('note', { name: 'Lot sizes and charges that stand in' })
    expect(within(note).getAllByRole('listitem').map((item) => item.textContent)).toEqual([LOT, CHARGES])
  })

  it('says an unknown net P&L in words, with no tone', () => {
    render(<DayEnd end={{ summary: { net_pnl: { value: null, n: 1, unit: 'paise' }, labels: [] } }} />)
    expect(figure('Net P&L')).toHaveTextContent('unknown')
    expect(figure('Net P&L')).not.toHaveAttribute('data-tone')
  })

  it('shows a day its filters leave out as traded, and says which filter and that a run counts nothing', () => {
    render(<DayEnd end={leftOut([{ filter: 'dte', day: 6, setting: [0, 1] }])} />)
    expect(figure('Net P&L')).toHaveTextContent('₹3,123.45')
    expect(figure('Net P&L')).toHaveAttribute('data-tone', 'gain')
    expect(figure('Gross P&L')).toHaveTextContent('₹3,304.00')
    expect(figure('Charges')).toHaveTextContent('₹180.55')
    expect(figure('Trades')).toHaveTextContent('4')
    expect(ended()).toHaveTextContent('excl. brokerage')
    expect(ended()).toHaveTextContent(
      "The strategy's DTE filter (0 to 1) leaves this day out (DTE 6), so a run counts nothing for it.",
    )
  })

  it('names every filter that leaves the day out, and a value the day lacks as unknown', () => {
    render(
      <DayEnd
        end={leftOut([
          { filter: 'dte', day: null, setting: [0, 2, 4] },
          { filter: 'vix', day: 1_150, setting: { op: 'above', value_x100: 1_200, at: 'entry', origin: null } },
          { filter: 'weekdays', day: 'fri', setting: ['mon', 'tue'] },
        ])}
      />,
    )
    expect(ended()).toHaveTextContent(
      "The strategy's DTE filter (0, 2 and 4), VIX filter (above 12.00 at entry) and weekday filter (Mon and Tue) leave this day out (DTE unknown, VIX 11.50, Fri), so a run counts nothing for it.",
    )
  })

  it('says a day left out by its dates or its regimes, and an unknown traded figure as unknown', () => {
    render(
      <DayEnd
        end={{
          summary: NOTHING,
          traded: { ...TRADED, net_pnl_paise: null },
          left_out_by: [
            { filter: 'excluded_dates', day: '2026-11-27', setting: ['2026-11-26', '2026-11-27'] },
            { filter: 'regimes', day: { trend: 'up' }, setting: { trend: ['down'], gap: ['none'] } },
          ],
        }}
      />,
    )
    expect(figure('Net P&L')).toHaveTextContent('unknown')
    expect(figure('Net P&L')).not.toHaveAttribute('data-tone')
    expect(ended()).toHaveTextContent(
      "The strategy's date filter (2 dates) and regime filter (Trend down, Opening gap none) leave this day out (2026-11-27 listed, Trend up, Opening gap unknown), so a run counts nothing for it.",
    )
  })

  it("names why a day left out has an unknown traded net, from the traded figures' own causes", () => {
    const late = { plan: 'the late plan', instrument_kind: 'index_option', from: LATER }
    const cause = { part: 'brokerage', fills: 4, trades: 2, days: 1, first_day: DAY, last_day: DAY, no_plan_row: [late] }
    render(
      <DayEnd
        end={{
          ...leftOut([{ filter: 'dte', day: 6, setting: [0, 1] }]),
          unknown: { causes: [], metrics: {} },
          traded: { ...TRADED, net_pnl_paise: null, labels: [] },
          traded_unknown: { causes: [cause], metrics: { net_pnl: [0] } },
        }}
      />,
    )
    expect(figure('Net P&L')).toHaveTextContent('unknown')
    expect(ended()).toHaveTextContent(
      `Brokerage unknown on 4 fills on ${DAY}: the late plan has no row in force for index options before ${LATER}`,
    )
  })

  it("takes the net's basis from the traded figures' labels", () => {
    render(<DayEnd end={{ ...leftOut([{ filter: 'weekdays', day: 'mon', setting: ['tue'] }]), traded: { ...TRADED, labels: [] } }} />)
    expect(figure('Net P&L')).toHaveTextContent('₹3,123.45')
    expect(ended()).not.toHaveTextContent('excl. brokerage')
  })

  it('shows a day its filters keep as traded and says nothing of a filter', () => {
    const kept = {
      net_pnl: { value: -4_200, n: 1, unit: 'paise' },
      gross_pnl: { value: 1_000, n: 1, unit: 'paise' },
      charges: { value: 5_200, n: 2, unit: 'paise' },
      trades: { value: 1, n: 1, unit: 'count' },
      labels: [],
    }
    const traded = { net_pnl_paise: -4_200, gross_pnl_paise: 1_000, charges_paise: 5_200, trades: 1 }
    render(<DayEnd end={{ summary: kept, traded, left_out_by: [] }} />)
    expect(figure('Net P&L')).toHaveTextContent('-₹42.00')
    expect(figure('Trades')).toHaveTextContent('1')
    expect(ended()).not.toHaveTextContent('excl. brokerage')
    expect(ended()).not.toHaveTextContent('leaves this day out')
    expect(ended()).not.toHaveTextContent('a run counts nothing')
  })
})
