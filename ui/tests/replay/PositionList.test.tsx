import { render, screen, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it, vi } from 'vitest'
import type { ClosedTrade, ReplayPosition } from '../../src/api/types/replay'
import { EMPTY_BOOK, addLevels } from '../../src/replay/levelBook'
import { PositionList } from '../../src/replay/PositionList'
import { CE, FUTURE, PE, at, instrumentsOf, position, trade } from './fixtures'

const onShow = vi.fn()

function list(positions: ReplayPosition[], closed: ClosedTrade[] = []) {
  onShow.mockReset()
  render(<PositionList positions={positions} closed={closed} instruments={instrumentsOf(CE, PE, FUTURE)} onShow={onShow} />)
}

function rows(name: string) {
  return within(screen.getByRole('list', { name })).getAllByRole('listitem')
}

function pnl(row: HTMLElement) {
  return row.querySelector('strong') as HTMLElement
}

describe('PositionList', () => {
  it('shows each open position in rupees, by its instrument, its leg counted from 1', () => {
    list([position(), position({ leg: 1, key: PE.key, qty: 65, avg_paise: 9_050, ltp_paise: 9_100, pnl_paise: -3_250 })])
    expect(screen.getByRole('heading', { name: 'Open (2)' })).toBeInTheDocument()
    const [sold, bought] = rows('Open positions')
    expect(within(sold).getByRole('button')).toHaveTextContent('Sell65 NIFTY 25,000 CE')
    expect(sold).toHaveTextContent('Leg 1: ₹101.70, now ₹90.00')
    expect(pnl(sold)).toHaveTextContent('₹760.50')
    expect(pnl(sold)).toHaveAttribute('data-tone', 'gain')
    expect(within(bought).getByRole('button')).toHaveTextContent('Buy65 NIFTY 25,000 PE')
    expect(bought).toHaveTextContent('Leg 2: ₹90.50, now ₹91.00')
    expect(pnl(bought)).toHaveAttribute('data-tone', 'loss')
  })

  it('says an unknown price and P&L are unknown, never a zero, and with no tone', () => {
    list([position({ avg_paise: null, ltp_paise: null, pnl_paise: null })])
    const [row] = rows('Open positions')
    expect(row).toHaveTextContent('Leg 1: unknown, now unknown')
    expect(pnl(row)).toHaveTextContent('unknown')
    expect(pnl(row)).not.toHaveAttribute('data-tone')
  })

  it('names a future by its name, as no strike is its', () => {
    list([position({ key: FUTURE.key })])
    expect(rows('Open positions')[0]).toHaveTextContent('NIFTY future 2026-11-24')
  })

  it('shows each closed position with its entry, its exit, its reason and its P&L', () => {
    list([], [trade()])
    expect(screen.getByRole('heading', { name: 'Closed (1)' })).toBeInTheDocument()
    expect(screen.queryByRole('list', { name: 'Open positions' })).not.toBeInTheDocument()
    const [row] = rows('Closed positions')
    expect(within(row).getByRole('button')).toHaveTextContent('Sell65 NIFTY 25,000 CE')
    expect(row).toHaveTextContent('Leg 1: ₹101.70 at 09:20:00, out at ₹120.00 at 09:30:00, stop loss')
    expect(pnl(row)).toHaveTextContent('-₹1,189.50')
    expect(pnl(row)).toHaveAttribute('data-tone', 'loss')
  })

  it('says an unknown exit price and P&L are unknown, and a trade left open is not closed', () => {
    list([], [
      trade({ exit_paise: null, pnl_paise: null }),
      trade({ leg: 1, key: PE.key, exit_ts: null, exit_paise: null, pnl_paise: null, reason: 'expiry' }),
    ])
    const [left, gone] = rows('Closed positions')
    expect(left).toHaveTextContent('Leg 2: ₹101.70 at 09:20:00, not closed')
    expect(gone).toHaveTextContent('out at unknown at 09:30:00, stop loss')
    expect(pnl(gone)).toHaveTextContent('unknown')
  })

  it('puts the last to close first, and keeps each trade of one leg', () => {
    list([], [
      trade(),
      trade({ entry_ts: at(1_000), exit_ts: at(1_500), reason: 'time_exit', pnl_paise: 500 }),
      trade({ entry_ts: at(950), exit_ts: at(980), reason: 'target', pnl_paise: 700 }),
    ])
    expect(rows('Closed positions').map((row) => row.textContent?.split(', ').at(-1))).toEqual(['exit time', 'target', 'stop loss'])
  })

  it('shows its chart when a position is pressed, open or closed', async () => {
    list([position()], [trade({ leg: 1, key: PE.key })])
    await userEvent.click(screen.getByRole('button', { name: /NIFTY 25,000 CE/ }))
    expect(onShow).toHaveBeenLastCalledWith(CE.key)
    await userEvent.click(screen.getByRole('button', { name: /NIFTY 25,000 PE/ }))
    expect(onShow).toHaveBeenLastCalledWith(PE.key)
  })

  it('keeps two legs on one strike with different keys as two rows, each with its own name', () => {
    list([position({ leg: 0, key: CE.key }), position({ leg: 0, key: PE.key, qty: 65 })])
    const [call, put] = rows('Open positions')
    expect(within(call).getByRole('button')).toHaveTextContent('Sell65 NIFTY 25,000 CE')
    expect(within(put).getByRole('button')).toHaveTextContent('Buy65 NIFTY 25,000 PE')
  })

  it('says there is no position yet', () => {
    list([])
    expect(screen.getByText('No position yet')).toBeInTheDocument()
    expect(screen.queryByRole('list')).not.toBeInTheDocument()
  })
})

describe('PositionList with the strategy levels', () => {
  it("states each open position's stop, target and R:R in words", () => {
    const entered = at(5)
    const fills = [{ ts: entered, leg: 0, key: CE.key, side: 'sell' as const, qty: 65, price_paise: 10_140, reason: 'entry' }]
    const book = addLevels(EMPTY_BOOK, {
      from_start: true,
      defs: [],
      from_ts: entered,
      after: [7],
      lines: {},
      steps: [
        { ts: entered, key: 'leg:0:stop', value: 13_140 },
        { ts: entered, key: 'leg:0:target', value: 8_140 },
        { ts: at(12), key: 'leg:0:stop', value: 12_640 },
      ],
      marks: [],
    })
    render(
      <PositionList
        positions={[position({ key: CE.key })]}
        closed={[]}
        fills={fills}
        levels={{ ...book, defs: [{ key: 'leg:0:stop', role: 'stop', unit: 'paise', chart: { type: 'leg', leg: 0 }, label: 'stop', condition: null, part: null, clock: 'step' }] }}
        position={at(12)}
        instruments={instrumentsOf(CE, PE, FUTURE)}
        onShow={onShow}
      />,
    )
    const [row] = rows('Open positions')
    expect(row).toHaveTextContent('stop ₹126.40, target ₹81.40, R:R 0.80')
  })
})
