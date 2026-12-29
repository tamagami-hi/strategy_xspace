import { screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it, vi } from 'vitest'
import type { Payoff } from '../../src/api/types/payoff'
import { json } from '../pages/admin/serve'
import { simRoutes, simState, simulate } from './page'
import { MARGIN, MARGIN_KEY, STRADDLE, payoffKey, payoffOf } from './payoff'

vi.mock('lightweight-charts', async () => (await import('../replay/lightweightCharts')).fakeCharts())

async function payoffShown(payoff: Payoff, extra: Record<string, ReturnType<typeof json>> = {}) {
  const routes = simRoutes({ [payoffKey()]: json(payoff), [MARGIN_KEY]: json(MARGIN), ...extra })
  const opened = await simulate(routes)
  opened.send(['state', simState(60, STRADDLE)])
  await screen.findByRole('tablist', { name: 'The analysis' })
  return opened
}

function figure(name: string) {
  return screen.getByRole('group', { name })
}

function bodyOf(tile: HTMLElement) {
  const copy = tile.cloneNode(true) as HTMLElement
  copy.querySelectorAll('[role="tooltip"]').forEach((tip) => tip.remove())
  return copy.textContent
}

function tipOf(name: string) {
  return within(figure(name)).getByRole('button', { name: `About ${name}` })
}

describe('the simulator payoff', () => {
  it('shows the payoff route’s figures, the margin and the Greeks, per unit or for the whole position', async () => {
    await payoffShown(payoffOf())
    await waitFor(() => expect(figure('Max profit')).toHaveTextContent('₹13,026.00'))
    expect(figure('Total MTM')).toHaveTextContent('₹1,001.00')
    expect(figure('Max loss')).toHaveTextContent('Unlimited')
    expect(figure('POP')).toHaveTextContent('46.4%')
    expect(within(figure('POP')).getByText('pop words')).toBeInTheDocument()
    expect(figure('Risk/reward')).toHaveTextContent('unknown: the profit or the loss is unlimited')
    expect(figure('Breakevens')).toHaveTextContent('₹24,799.60 · ₹25,200.40')
    expect(await screen.findByRole('group', { name: 'Margin in use' })).toHaveTextContent('₹2,24,500.00')
    expect(figure('Delta')).toHaveTextContent('-0.03')
    expect(figure('Theta')).toHaveTextContent('13.50')
    await userEvent.click(screen.getByRole('checkbox', { name: 'Whole position (lots × lot size)' }))
    expect(figure('Delta')).toHaveTextContent('-1.95')
    expect(figure('Gamma')).toHaveTextContent('-0.0507')
    expect(figure('Theta')).toHaveTextContent('877.50')
    expect(figure('Vega')).toHaveTextContent('-2,197.00')
    expect(screen.getByRole('img', { name: 'Payoff at expiry and today' })).toBeInTheDocument()
  })

  it('keeps each tile to its label and its figure, and puts each explanation behind the tile’s ⓘ', async () => {
    await payoffShown(payoffOf())
    await waitFor(() => expect(bodyOf(figure('POP'))).toBe('POP46.4%'))
    expect(tipOf('POP')).toHaveAccessibleDescription('pop words')
    expect(bodyOf(figure('Total MTM'))).toBe('Total MTM₹1,001.00')
    expect(tipOf('Total MTM')).toHaveAccessibleDescription('the whole book, every leg included or not, gross at LTP')
    expect(bodyOf(figure('Risk/reward'))).toBe('Risk/rewardunknown')
    expect(tipOf('Risk/reward')).toHaveAccessibleDescription('unknown: the profit or the loss is unlimited')
    expect(bodyOf(figure('Max profit'))).toBe('Max profit₹13,026.00')
    expect(within(figure('Max profit')).queryByRole('button')).not.toBeInTheDocument()
    expect(bodyOf(figure('Delta'))).toBe('Delta-0.03')
    expect(tipOf('Delta')).toHaveAccessibleDescription('Total per unit of the lot size')
    expect(screen.queryByText(/^Totals? per unit of the lot size$/, { ignore: '[role="tooltip"]' })).not.toBeInTheDocument()
  })

  it("shows the server's risk/reward, the max loss over the max profit, and works none of its own (Q176)", async () => {
    await payoffShown(payoffOf({ max_loss_paise: -2_605_200, max_loss_unbounded: false, risk_reward: 1.75 }))
    await waitFor(() => expect(figure('Risk/reward')).toHaveTextContent('1.75'))
    expect(figure('Risk/reward')).not.toHaveTextContent('2.00')
  })

  it('says why risk/reward is unknown when a side has no loss', async () => {
    await payoffShown(payoffOf({ max_loss_paise: 0, max_loss_unbounded: false, risk_reward: null }))
    await waitFor(() => expect(figure('Risk/reward')).toHaveTextContent('unknown: it needs both a profit and a loss'))
  })

  it('names each unknown with the server’s words and never makes a figure up', async () => {
    const unknown = payoffOf({
      greeks: null,
      greeks_unknown: [{ leg: 2, code: 'no_quote', words: 'the put has no quote at the second' }],
      max_profit_paise: null,
      max_profit_unbounded: null,
      max_loss_paise: null,
      max_loss_unbounded: null,
      breakevens_paise: null,
      pop: null,
      pop_unknown: { code: 'other_expiry', words: 'the chain at the second has no ATM IV for the horizon’s expiry' },
      risk_reward: null,
      unknown: { code: 'no_chain', words: 'no chain file holds the day' },
    })
    await payoffShown(unknown)
    await waitFor(() => expect(figure('Max profit')).toHaveTextContent('unknown: no chain file holds the day'))
    expect(figure('Breakevens')).toHaveTextContent('unknown: no chain file holds the day')
    expect(figure('Risk/reward')).toHaveTextContent('unknown: no chain file holds the day')
    expect(figure('POP')).toHaveTextContent('unknown: the chain at the second has no ATM IV for the horizon’s expiry')
    expect(figure('Delta')).toHaveTextContent('unknown: leg 2: the put has no quote at the second')
  })

  it('reads the payoff of the included legs only, and none when every leg is left out', async () => {
    const callOnly = payoffOf({ legs: payoffOf().legs.slice(0, 1), max_profit_paise: 1_000 })
    const { sent } = await payoffShown(payoffOf(), { [payoffKey('&include=1')]: json(callOnly) })
    await waitFor(() => expect(figure('Max profit')).toHaveTextContent('₹13,026.00'))
    await userEvent.click(screen.getByRole('tab', { name: 'Positions' }))
    await userEvent.click(screen.getByRole('checkbox', { name: 'Include leg 2 in the payoff' }))
    await waitFor(() => expect(figure('Max profit')).toHaveTextContent('₹10.00'))
    await userEvent.click(screen.getByRole('checkbox', { name: 'Include leg 1 in the payoff' }))
    expect(await screen.findByText('No leg is included in the payoff: tick one on Positions.')).toBeInTheDocument()
    expect(sent.filter((each) => each.path.includes('include=&') || each.path.endsWith('include='))).toEqual([])
  })

  it('says a book with no leg has no payoff, and reads none', async () => {
    const { sent } = await simulate(simRoutes())
    expect(await screen.findByText('No leg placed yet: buy or sell on the Option Chain.')).toBeInTheDocument()
    expect(sent.filter((each) => each.path.includes('/payoff'))).toEqual([])
  })
})

describe('the simulator Greeks', () => {
  it('lists each leg’s IV and Greeks and their total, and an unknown leg’s cause', async () => {
    const one = payoffOf()
    const unpriced = { ...one.legs[1], iv: null, greeks: null, unknown: { code: 'no_quote', words: 'the put has no quote at the second' } }
    await payoffShown({ ...one, legs: [one.legs[0], unpriced], greeks: null, greeks_unknown: [{ leg: 2, ...unpriced.unknown }] })
    await userEvent.click(screen.getByRole('tab', { name: 'Greeks' }))
    const table = await screen.findByRole('table', { name: 'Greeks by leg' })
    const call = within(table).getByRole('row', { name: /Sell NIFTY 25,000 CE/ })
    expect(call).toHaveTextContent('12.10%')
    expect(call).toHaveTextContent('-0.50')
    expect(within(table).getByRole('row', { name: /Sell NIFTY 25,000 PE/ })).toHaveTextContent('unknown: the put has no quote at the second')
    expect(within(table).getByRole('row', { name: /Total/ })).toHaveTextContent('unknown: leg 2: the put has no quote at the second')
    await userEvent.click(screen.getByRole('checkbox', { name: 'Whole position (lots × lot size)' }))
    expect(within(table).getByRole('row', { name: /Sell NIFTY 25,000 CE/ })).toHaveTextContent('-32.50')
  })

  it("marks a leg whose close gives no volatility, so that its IV is the other side's (SRC-16)", async () => {
    const one = payoffOf()
    const other = { ...one.legs[0], iv_other_side: true }
    await payoffShown({ ...one, legs: [other, one.legs[1]] })
    await userEvent.click(screen.getByRole('tab', { name: 'Greeks' }))
    const table = await screen.findByRole('table', { name: 'Greeks by leg' })
    const call = within(table).getByRole('row', { name: /Sell NIFTY 25,000 CE/ })
    expect(call).toHaveTextContent('12.10%pe')
    expect(within(call).getByTitle("The call's close gives no volatility of its own, so this is the put's at the same strike.")).toBeInTheDocument()
    const put = within(table).getByRole('row', { name: /Sell NIFTY 25,000 PE/ })
    expect(within(put).queryByTitle(/volatility of its own/)).not.toBeInTheDocument()
  })

  it('shows each leg per unit unticked, whatever the lots held, the total per unit of the lot size, and the whole position ticked (UI-19, Q193)', async () => {
    const one = payoffOf()
    const twice = (greeks: NonNullable<Payoff['legs'][number]['greeks']>) => ({ delta: greeks.delta * 2, gamma: greeks.gamma * 2, theta: greeks.theta * 2, vega: greeks.vega * 2 })
    const legs = one.legs.map((leg) => ({ ...leg, open_lots: 2, quantity: leg.quantity * 2, greeks: twice(leg.greeks!) }))
    await payoffShown({ ...one, legs, greeks: twice(one.greeks!) })
    await userEvent.click(screen.getByRole('tab', { name: 'Greeks' }))
    const table = await screen.findByRole('table', { name: 'Greeks by leg' })
    const call = () => within(table).getByRole('row', { name: /Sell NIFTY 25,000 CE/ })
    const total = () => within(table).getByRole('row', { name: /Total/ })
    expect(call()).toHaveTextContent('-0.50')
    expect(call()).toHaveTextContent('7.00')
    expect(total()).toHaveTextContent('Total per unit of the lot size')
    expect(total()).toHaveTextContent('-0.06')
    expect(total()).toHaveTextContent('27.00')
    expect(screen.getByRole('checkbox', { name: 'Whole position (lots × lot size)' })).not.toBeChecked()
    await userEvent.click(screen.getByRole('checkbox', { name: 'Whole position (lots × lot size)' }))
    expect(call()).toHaveTextContent('-65.00')
    expect(total()).not.toHaveTextContent('per unit of the lot size')
    expect(total()).toHaveTextContent('-3.90')
    expect(total()).toHaveTextContent('1,755.00')
  })

  it('weights each leg by its lots, so 2 lots sold against 1 bought read short both ways (Q193)', async () => {
    const one = payoffOf()
    const sold = { ...one.legs[0], strike_paise: 2_600_000, open_lots: 2, quantity: -130, greeks: { delta: -52, gamma: -0.026, theta: 910, vega: -2_210 } }
    const bought = { ...one.legs[0], leg: 2, strike_paise: 2_580_000, side: 'buy' as const, open_lots: 1, quantity: 65, greeks: { delta: 35.75, gamma: 0.013, theta: -455, vega: 1_105 } }
    await payoffShown({ ...one, legs: [sold, bought], greeks: { delta: -16.25, gamma: -0.013, theta: 455, vega: -1_105 } })
    await waitFor(() => expect(figure('Delta')).toHaveTextContent('-0.25'))
    expect(tipOf('Delta')).toHaveAccessibleDescription('Total per unit of the lot size')
    await userEvent.click(screen.getByRole('tab', { name: 'Greeks' }))
    const table = await screen.findByRole('table', { name: 'Greeks by leg' })
    const total = () => within(table).getByRole('row', { name: /Total/ })
    expect(total()).toHaveTextContent('-0.25')
    expect(total()).toHaveTextContent('7.00')
    await userEvent.click(screen.getByRole('checkbox', { name: 'Whole position (lots × lot size)' }))
    expect(total()).toHaveTextContent('-16.25')
  })
})
