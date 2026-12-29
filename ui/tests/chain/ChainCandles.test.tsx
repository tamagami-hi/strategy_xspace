import { render, screen, within } from '@testing-library/react'
import { describe, expect, it } from 'vitest'
import type { Chain, ChainSide } from '../../src/api/types/market'
import { ChainTable } from '../../src/chain/ChainTable'

const FROM_THE_PUT = "The call's close gives no volatility of its own, so this is the put's at the same strike."
const FROM_THE_CALL = "The put's close gives no volatility of its own, so this is the call's at the same strike."

function side(over: Partial<ChainSide>): ChainSide {
  return { key: null, ltp_paise: 10_000, bid_paise: null, ask_paise: null, oi: 1500, volume: 20, iv: 0.1234, delta: 0.5, greeks_unknown: null, ...over }
}

function chain(strikes: Chain['strikes'], rate: number | null = 55_000_000): Chain {
  return {
    ts: Date.UTC(2026, 9, 29, 3, 50),
    spot_paise: 2_420_000,
    vix_x100: 1250,
    expiry: '2026-11-03',
    forward_paise: 2_421_000,
    risk_free_rate_ppb: rate,
    source: 'candles',
    greeks_source: 'black76',
    step_seconds: 60,
    strikes,
  }
}

function cellsOf(strike: RegExp) {
  const row = screen.getByRole('rowheader', { name: strike }).closest('tr')
  if (!row) {
    throw new Error(`no row for ${strike}`)
  }
  return within(row).getAllByRole('cell')
}

describe('a candle chain on any date (SRC-16)', () => {
  it("names its IV and delta our own, and marks each IV that is the other side's", () => {
    const call = side({ iv: 0.1876, delta: 0.91, iv_other_side: true })
    const put = side({ iv: 0.1432, delta: -0.98, iv_other_side: true })
    render(
      <ChainTable
        chain={chain([
          { strike_paise: 2_420_000, ce: side({ iv_other_side: false }), pe: put },
          { strike_paise: 2_430_000, ce: call, pe: side({}) },
        ])}
      />,
    )
    const table = screen.getByRole('table', { name: 'Option chain' })
    expect(within(table).getAllByRole('columnheader', { name: 'IV, our own' })).toHaveLength(2)
    expect(within(table).getAllByRole('columnheader', { name: 'Delta, our own' })).toHaveLength(2)
    const [, iv, delta] = cellsOf(/^₹24,300\.00/)
    expect(iv).toHaveTextContent('18.76%pe')
    expect(within(iv).getByTitle(FROM_THE_PUT)).toHaveTextContent('pe')
    expect(delta).toHaveTextContent(/^0\.91$/)
    const own = cellsOf(/^₹24,200\.00/)
    expect(own[1]).toHaveTextContent(/^12\.34%$/)
    const putIv = own[own.length - 2]
    expect(putIv).toHaveTextContent('14.32%ce')
    expect(within(putIv).getByTitle(FROM_THE_CALL)).toBeInTheDocument()
  })

  it('says why ours could not price a candle in words of its close, not of a bid and ask', () => {
    const unpriced = side({ iv: null, delta: null, greeks_unknown: 'under_intrinsic' })
    render(<ChainTable chain={chain([{ strike_paise: 2_420_000, ce: unpriced, pe: side({}) }])} />)
    const why = "IV and delta unknown: the candle's close is at or under the intrinsic value, and the other side of the strike has no IV either"
    expect(screen.getByText('unknown: under intrinsic value')).toHaveAttribute('title', why)
  })

  it('says of an option that did not trade in the minute that it did not, and names no bid or ask', () => {
    const quiet = side({ ltp_paise: null, oi: null, volume: null, iv: null, delta: null, greeks_unknown: 'no_quote' })
    render(<ChainTable chain={chain([{ strike_paise: 2_420_000, ce: quiet, pe: side({}) }])} />)
    const why = 'IV and delta unknown: the option did not trade in this minute, so it has no close'
    expect(screen.getByText('unknown: not traded')).toHaveAttribute('title', why)
  })
})
