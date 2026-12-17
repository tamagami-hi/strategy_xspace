import { render, screen, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it, vi } from 'vitest'
import type { Chain, ChainSide } from '../../src/api/types/market'
import { atmStrike } from '../../src/chain/atm'
import { ChainTable } from '../../src/chain/ChainTable'

function side(ltp: number | null): ChainSide {
  return { key: null, ltp_paise: ltp, bid_paise: 10000, ask_paise: 10100, oi: 1500, volume: 20, iv: 0.1234, delta: 0.5 }
}

const CHAIN: Chain = {
  ts: Date.UTC(2026, 9, 30, 3, 50),
  spot_paise: 2_500_400,
  vix_x100: 1400,
  expiry: '2026-11-03',
  forward_paise: 2_501_000,
  risk_free_rate_ppb: 55_000_000,
  strikes: [
    { strike_paise: 2_490_000, ce: side(15000), pe: null },
    { strike_paise: 2_500_000, ce: side(10250), pe: side(9875) },
    { strike_paise: 2_510_000, ce: null, pe: side(14000) },
  ],
}

function named(strike: string) {
  return new RegExp(`^${strike.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')}( |$)`)
}

function row(strike: string) {
  const found = screen.getByRole('rowheader', { name: named(strike) }).closest('tr')
  if (!found) {
    throw new Error(`no row for ${strike}`)
  }
  return within(found)
}

describe('ChainTable', () => {
  it('puts the strikes down the middle, calls left and puts right, with no note above them', () => {
    render(<ChainTable chain={CHAIN} />)
    const names = screen.getAllByRole('columnheader').map((cell) => cell.textContent)
    expect(names.slice(0, 3)).toEqual(['Calls (CE)', 'Strike', 'Puts (PE)'])
    expect(names.slice(3, 9)).toEqual(['OI', 'IV', 'Delta', 'Bid', 'Ask', 'LTP'])
    expect(names.slice(9)).toEqual(['LTP', 'Bid', 'Ask', 'Delta', 'IV', 'OI'])
    expect(screen.queryByText(/Forward|Calls left|Max pain ₹|IV and delta unknown on/)).not.toBeInTheDocument()
    expect(row('₹25,000.00').getByText('₹102.50')).toBeInTheDocument()
  })

  it('marks the strike nearest the spot as ATM, and a tie takes the lower', () => {
    expect(atmStrike(CHAIN)).toBe(2_500_000)
    expect(atmStrike({ ...CHAIN, spot_paise: 2_505_000 })).toBe(2_500_000)
    expect(atmStrike({ ...CHAIN, spot_paise: null })).toBeNull()
    render(<ChainTable chain={CHAIN} />)
    expect(screen.getByRole('rowheader', { name: /^₹25,000\.00 ATM/ }).closest('tr')).toHaveAttribute('data-atm', 'true')
    expect(screen.getByRole('rowheader', { name: '₹24,900.00' }).closest('tr')).toHaveAttribute('data-atm', 'false')
  })

  it('marks no strike ATM when the spot is more than half a strike gap beyond the listed strikes, and says so', () => {
    expect(atmStrike({ ...CHAIN, spot_paise: 2_485_000 })).toBe(2_490_000)
    expect(atmStrike({ ...CHAIN, spot_paise: 2_484_999 })).toBeNull()
    expect(atmStrike({ ...CHAIN, spot_paise: 2_515_001 })).toBeNull()
    render(<ChainTable chain={{ ...CHAIN, spot_paise: 2_600_000 }} />)
    expect(screen.queryByText('ATM')).not.toBeInTheDocument()
    expect(screen.getByText('No strike is ATM: the spot lies more than half a strike gap beyond the listed strikes.')).toBeInTheDocument()
  })

  it('opens with the ATM strike in the middle of its window, and leaves it where it is scrolled to after', () => {
    const height = vi.spyOn(HTMLElement.prototype, 'clientHeight', 'get').mockReturnValue(300)
    const rowHeight = vi.spyOn(HTMLElement.prototype, 'offsetHeight', 'get').mockReturnValue(20)
    const top = vi.spyOn(HTMLElement.prototype, 'offsetTop', 'get').mockReturnValue(640)
    const { rerender, container } = render(<ChainTable chain={CHAIN} tall />)
    const scroller = container.querySelector('[data-tall="true"]') as HTMLElement
    expect(scroller.scrollTop).toBe(500)
    scroller.scrollTop = 40
    rerender(<ChainTable chain={{ ...CHAIN, spot_paise: 2_510_000 }} tall />)
    expect(scroller.scrollTop).toBe(40)
    for (const spy of [height, rowHeight, top]) {
      spy.mockRestore()
    }
  })

  it('groups the open interest the Indian way', () => {
    render(<ChainTable chain={{ ...CHAIN, strikes: [{ ...CHAIN.strikes[1], ce: { ...side(10250), oi: 2_327_780 } }] }} />)
    expect(row('₹25,000.00').getByText('23,27,780')).toBeInTheDocument()
    expect(row('₹25,000.00').getByText('1,500')).toBeInTheDocument()
  })

  it('leaves an absent side blank, never a zero', () => {
    render(<ChainTable chain={CHAIN} />)
    const cells = row('₹24,900.00').getAllByRole('cell')
    expect(cells.slice(6).map((cell) => cell.textContent)).toEqual(['', '', '', '', '', ''])
  })

  it('says no rate entered where a day has no risk-free rate', () => {
    const noRate = { ...CHAIN, risk_free_rate_ppb: null, strikes: [{ ...CHAIN.strikes[1], ce: { ...side(10250), iv: null, delta: null } }] }
    render(<ChainTable chain={noRate} />)
    expect(row('₹25,000.00').getAllByText('no rate entered').length).toBeGreaterThan(0)
  })

  it('says once for both why an IV and a delta are unknown, in plain words, with no count above the table', () => {
    const noBid = { ...side(10250), bid_paise: null, iv: null, delta: null, greeks_unknown: 'no_bid' as const }
    const deep = { ...side(9875), iv: null, delta: null, greeks_unknown: 'under_intrinsic' as const }
    const deeper = { ...side(14000), iv: null, delta: null, greeks_unknown: 'under_intrinsic' as const }
    const strikes = [
      { strike_paise: 2_500_000, ce: noBid, pe: deep },
      { strike_paise: 2_510_000, ce: null, pe: deeper },
    ]
    render(<ChainTable chain={{ ...CHAIN, strikes }} />)
    const cells = row('₹25,100.00').getAllByRole('cell')
    expect(cells.map((cell) => cell.textContent).slice(6)).toEqual(['₹140.00', '₹100.00', '₹101.00', 'unknown: under intrinsic value', '1,500'])
    const merged = cells[9]
    expect(merged).toHaveAttribute('colspan', '2')
    expect(merged).toHaveAttribute('title', 'IV and delta unknown: the mid of the bid and ask is at or under the intrinsic value')
    expect(screen.getByText('unknown: no bid')).toHaveAttribute('title', 'IV and delta unknown: no bid')
    expect(screen.queryByText(/IV and delta unknown on/)).not.toBeInTheDocument()
  })

  it('says nothing about unknown greeks when every side has its IV and delta', () => {
    render(<ChainTable chain={CHAIN} />)
    expect(screen.queryByText(/IV and delta unknown/)).not.toBeInTheDocument()
  })

  it('heads the calls and the puts and marks every cell with its side', () => {
    render(<ChainTable chain={CHAIN} />)
    expect(screen.getByRole('columnheader', { name: 'Calls (CE)' })).toHaveAttribute('colspan', '6')
    expect(screen.getByRole('columnheader', { name: 'Puts (PE)' })).toHaveAttribute('colspan', '6')
    const sides = row('₹25,000.00').getAllByRole('cell').map((cell) => cell.getAttribute('data-side'))
    expect(sides).toEqual([...Array(6).fill('CE'), ...Array(6).fill('PE')])
  })

  it('shades the cells in the money at the spot: calls below it, puts above it', () => {
    render(<ChainTable chain={CHAIN} />)
    const shaded = (strike: string) => row(strike).getAllByRole('cell').map((cell) => cell.getAttribute('data-itm'))
    expect(shaded('₹24,900.00')).toEqual([...Array(6).fill('true'), ...Array(6).fill('false')])
    expect(shaded('₹25,000.00')).toEqual([...Array(6).fill('true'), ...Array(6).fill('false')])
    expect(shaded('₹25,100.00')).toEqual([...Array(6).fill('false'), ...Array(6).fill('true')])
    expect(screen.queryByText(/Calls left, puts right/)).not.toBeInTheDocument()
  })

  it('shades nothing in the money when the spot is unknown, and says so', () => {
    const { container } = render(<ChainTable chain={{ ...CHAIN, spot_paise: null }} />)
    expect(container.querySelectorAll('[data-itm="true"]')).toHaveLength(0)
    expect(screen.getByText('The spot is unknown at this second, so nothing is shaded in the money.')).toBeInTheDocument()
  })

  it('marks ATM and max pain on their strikes in words', () => {
    const held = (strike: number, calls: number, puts: number) => ({
      strike_paise: strike,
      ce: { ...side(100), oi: calls },
      pe: { ...side(100), oi: puts },
    })
    const chain = { ...CHAIN, strikes: [held(2_490_000, 10, 10), held(2_500_000, 10, 10), held(2_510_000, 10, 1000)] }
    render(<ChainTable chain={chain} />)
    expect(screen.getByRole('rowheader', { name: '₹25,000.00 ATM' }).closest('tr')).toHaveAttribute('data-max-pain', 'false')
    expect(screen.getByRole('rowheader', { name: '₹25,100.00 Max pain' }).closest('tr')).toHaveAttribute('data-max-pain', 'true')
    expect(screen.queryByText(/where option holders would be paid least/)).not.toBeInTheDocument()
  })

  it('says nothing of max pain while it is known, and says so when it is unknown', () => {
    const { unmount } = render(<ChainTable chain={CHAIN} />)
    expect(screen.getByRole('rowheader', { name: '₹25,000.00 ATM Max pain' })).toBeInTheDocument()
    expect(screen.queryByText(/strikes left out/)).not.toBeInTheDocument()
    unmount()
    const closed = { ...CHAIN, strikes: [{ ...CHAIN.strikes[1], ce: { ...side(10250), oi: 0 }, pe: { ...side(9875), oi: 0 } }] }
    render(<ChainTable chain={closed} />)
    expect(screen.getByText('Max pain unknown: no open interest on the 1 strike read.')).toBeInTheDocument()
    expect(screen.queryByText('Max pain', { selector: 'span' })).not.toBeInTheDocument()
  })

  it('hands a clicked cell to the picker, and offers no button without one', async () => {
    const pick = vi.fn()
    const { unmount } = render(<ChainTable chain={CHAIN} onPick={pick} />)
    await userEvent.click(screen.getByRole('button', { name: 'PE ₹25,000.00 LTP ₹98.75' }))
    expect(pick).toHaveBeenCalledWith({ strikePaise: 2_500_000, side: 'PE', cell: CHAIN.strikes[1].pe })
    unmount()
    render(<ChainTable chain={CHAIN} />)
    expect(screen.queryByRole('button')).not.toBeInTheDocument()
  })

  it('writes a dash for bid and ask on a candle day, with the reason in its title and name, and keeps an absent side blank', () => {
    const candle = { ...side(10000), bid_paise: null, ask_paise: null }
    const strikes = [
      { strike_paise: 2_500_000, ce: candle, pe: candle },
      { strike_paise: 2_510_000, ce: null, pe: candle },
    ]
    render(<ChainTable chain={{ ...CHAIN, source: 'candles', strikes }} fit />)
    const cells = row('₹25,000').getAllByRole('cell', { name: 'candles hold no bid or ask' })
    expect(cells).toHaveLength(4)
    for (const cell of cells) {
      expect(cell).toHaveTextContent(/^—$/)
      expect(cell).toHaveAttribute('title', 'candles hold no bid or ask')
    }
    const absent = row('₹25,100').getAllByRole('cell').map((cell) => cell.textContent)
    expect(absent.slice(0, 6)).toEqual(['', '', '', '', '', ''])
    expect(row('₹25,100').getAllByRole('cell', { name: 'candles hold no bid or ask' })).toHaveLength(2)
    expect(screen.queryByText('not in candles')).not.toBeInTheDocument()
  })

  it('says unknown for a value a present side does not have, and keeps an absent side blank', () => {
    const unknown = { ...side(null), bid_paise: null, oi: null, iv: null, delta: null }
    render(<ChainTable chain={{ ...CHAIN, strikes: [{ strike_paise: 2_500_000, ce: unknown, pe: null }] }} />)
    const cells = row('₹25,000.00').getAllByRole('cell').map((cell) => cell.textContent)
    expect(cells.slice(0, 6)).toEqual(['unknown', 'unknown', 'unknown', 'unknown', '₹101.00', 'unknown'])
    expect(cells.slice(6)).toEqual(['', '', '', '', '', ''])
  })
})
