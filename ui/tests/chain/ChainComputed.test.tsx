import { render, screen, within } from '@testing-library/react'
import { describe, expect, it } from 'vitest'
import type { Chain, ChainSide } from '../../src/api/types/market'
import { ChainTable } from '../../src/chain/ChainTable'

const COMPUTED = "computed: Black-76 on the candle's close at the repo rate, as FYERS gave none"

function side(over: Partial<ChainSide>): ChainSide {
  return { key: null, ltp_paise: 10_000, bid_paise: null, ask_paise: null, oi: 1500, volume: 20, iv: 0.1234, delta: 0.5, greeks_unknown: null, ...over }
}

function chain(source: Chain['greeks_source'], strikes: Chain['strikes']): Chain {
  return {
    ts: Date.UTC(2026, 9, 29, 3, 50),
    spot_paise: 2_420_000,
    vix_x100: 1250,
    expiry: '2026-11-03',
    forward_paise: null,
    risk_free_rate_ppb: null,
    source: 'candles',
    greeks_source: source,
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

describe('a candle chain from 2026-09-01 (SRC-16)', () => {
  it('names its IV and delta FYERS or computed, and marks each computed value with its title', () => {
    const computed = side({ iv: 0.1876, delta: 0.21, iv_computed: true, delta_computed: true })
    const halfway = side({ iv: 0.1432, delta: -0.38, iv_computed: true, delta_computed: false })
    render(
      <ChainTable
        chain={chain('fyers_or_computed', [
          { strike_paise: 2_420_000, ce: side({ iv_computed: false, delta_computed: false }), pe: halfway },
          { strike_paise: 2_430_000, ce: computed, pe: side({}) },
        ])}
      />,
    )
    const table = screen.getByRole('table', { name: 'Option chain' })
    expect(within(table).getAllByRole('columnheader', { name: 'IV, FYERS or computed' })).toHaveLength(2)
    expect(within(table).getAllByRole('columnheader', { name: 'Delta, FYERS or computed' })).toHaveLength(2)
    const [, iv, delta] = cellsOf(/^₹24,300\.00/)
    expect(iv).toHaveTextContent('18.76%c')
    expect(iv).toHaveAttribute('data-computed', 'true')
    expect(within(iv).getByTitle(COMPUTED)).toHaveTextContent('c')
    expect(within(delta).getByTitle(COMPUTED)).toBeInTheDocument()
    const fyers = cellsOf(/^₹24,200\.00/)
    expect(fyers[1]).toHaveTextContent('12.34%')
    expect(fyers[1]).not.toHaveAttribute('data-computed')
    expect(within(fyers[1]).queryByTitle(COMPUTED)).not.toBeInTheDocument()
    const putIv = fyers[fyers.length - 2]
    const putDelta = fyers[fyers.length - 3]
    expect(within(putIv).getByTitle(COMPUTED)).toBeInTheDocument()
    expect(putDelta).toHaveTextContent('-0.38')
    expect(within(putDelta).queryByTitle(COMPUTED)).not.toBeInTheDocument()
  })

  it('says why Black-76 could not price a candle in words of its close, not of a bid and ask', () => {
    const unpriced = side({ iv: null, delta: null, greeks_unknown: 'under_intrinsic' })
    render(<ChainTable chain={chain('fyers_or_computed', [{ strike_paise: 2_420_000, ce: unpriced, pe: side({}) }])} />)
    const cell = screen.getByText('unknown: under intrinsic value')
    expect(cell).toHaveAttribute('title', "IV and delta unknown: the candle's close is at or under the intrinsic value")
  })

  it('keeps a chain before the cut named FYERS alone, with nothing marked computed', () => {
    const none = side({ iv: null, delta: null, greeks_unknown: 'fyers_none' })
    render(<ChainTable chain={chain('fyers', [{ strike_paise: 2_420_000, ce: none, pe: side({}) }])} />)
    expect(screen.getAllByRole('columnheader', { name: 'IV, FYERS' })).toHaveLength(2)
    expect(screen.queryByTitle(COMPUTED)).not.toBeInTheDocument()
    expect(screen.getByText('unknown: none from FYERS')).toBeInTheDocument()
  })
})
