import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import { render, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it, vi } from 'vitest'
import type { BookLeg, LegRulesAsked, LegRuleState } from '../../src/api/types/book'
import { LegsTab } from '../../src/simulator/LegsTab'
import { json, type Sent } from '../pages/admin/serve'
import { at } from '../replay/fixtures'
import { bookOf, leg, simRoutes, simState, simulate } from './page'

vi.mock('lightweight-charts', async () => (await import('../replay/lightweightCharts')).fakeCharts())

const RULES: LegRulesAsked = {
  risk: { stop_loss: { type: 'pct', value: 25 }, target: null, trailing: null, timed_trailing: null, lock_and_trail: null, check_on: { type: 'ltp' } },
  reentry: { on: 'stop_loss', type: 're_cost', max_count: 1 },
}

const STATE: LegRuleState = {
  leg: 1,
  stop_paise: 12_712.5,
  stop_underlying_paise: null,
  stop_delta: null,
  target_paise: null,
  target_underlying_paise: null,
  target_delta: null,
  waiting: null,
  reentries: 0,
  reentries_left: 1,
  events: [{ ts: at(120), kind: 'exit', leg: 1, reason: 'stop', price_paise: 12_800 }],
}

function rulesSent(sent: Sent[]) {
  return sent.filter((each) => each.path.endsWith('/risk')).map(({ method, path, body }) => ({ method, path, body }))
}

async function showLegs() {
  await userEvent.click(await screen.findByRole('tab', { name: 'Legs' }))
}

describe('the simulator Legs tab', () => {
  it('sits between Payoff and Greeks and points to the chain while no leg is placed', async () => {
    await simulate()
    const tabs = within(screen.getByRole('tablist', { name: 'The analysis' })).getAllByRole('tab')
    expect(tabs.map((tab) => tab.textContent)).toEqual(['Payoff', 'Legs', 'Greeks', 'Charts', 'Alerts', 'Activity'])
    await showLegs()
    expect(await screen.findByText('No leg placed yet: buy or sell on the Option Chain.')).toBeInTheDocument()
  })

  it('saves a stop and a re-entry on a placed leg and clears them', async () => {
    const book = bookOf(90, [leg()])
    const routes = simRoutes({
      'GET /api/v1/replays/r1': json(simState(90, book)),
      'PUT /api/v1/replays/r1/legs/1/risk': json(book),
      'DELETE /api/v1/replays/r1/legs/1/risk': json(book),
    })
    const { sent } = await simulate(routes, simState(90, book))
    await showLegs()
    await userEvent.click(await screen.findByRole('button', { name: 'Settings of leg 1' }))
    const form = await screen.findByRole('form', { name: 'Rules of leg 1' })
    await userEvent.selectOptions(within(form).getByRole('combobox', { name: 'Stop in' }), '% of premium')
    await userEvent.type(within(form).getByRole('textbox', { name: 'Stop' }), '25')
    await userEvent.selectOptions(within(form).getByRole('combobox', { name: 'Re-enter' }), 'After a stop')
    await userEvent.type(within(form).getByRole('textbox', { name: 'At most' }), '1')
    expect(within(form).getByRole('button', { name: 'Clear' })).toBeDisabled()
    await userEvent.click(within(form).getByRole('button', { name: 'Save' }))
    await waitFor(() => expect(rulesSent(sent)).toEqual([{ method: 'PUT', path: '/api/v1/replays/r1/legs/1/risk', body: RULES }]))
  })

  it('shows the stop now, how far it is, and each exit the rules made', async () => {
    const ruled = leg({ risk: RULES, rules: STATE, ltp_paise: 9_000 })
    const book = bookOf(150, [ruled])
    const routes = simRoutes({
      'GET /api/v1/replays/r1': json(simState(150, book)),
      'DELETE /api/v1/replays/r1/legs/1/risk': json(book),
    })
    const { sent } = await simulate(routes, simState(150, book))
    await showLegs()
    const shown = await screen.findByLabelText('State of leg 1')
    expect(shown).toHaveTextContent('Stop at premium ₹127.13, 36.50% of premium away')
    expect(shown).toHaveTextContent('No trail')
    expect(shown).toHaveTextContent('0 re-entries, 1 left')
    expect(within(shown).getByRole('list', { name: 'Rule exits and re-entries of leg 1' })).toHaveTextContent('leg 1 exited by its stop at ₹128.00')
    await userEvent.click(screen.getByRole('button', { name: 'Settings of leg 1' }))
    const form = screen.getByRole('form', { name: 'Rules of leg 1' })
    expect(within(form).getByRole('textbox', { name: 'Stop' })).toHaveValue('25')
    await userEvent.click(within(form).getByRole('button', { name: 'Clear' }))
    await waitFor(() => expect(rulesSent(sent)).toEqual([{ method: 'DELETE', path: '/api/v1/replays/r1/legs/1/risk', body: undefined }]))
  })
})

function shown(legs: BookLeg[], candles: boolean) {
  const client = new QueryClient()
  const book = bookOf(150, legs)
  render(
    <QueryClientProvider client={client}>
      <LegsTab id="r1" underlying="NIFTY" book={book} spot={null} candles={candles} />
    </QueryClientProvider>,
  )
}

const TRAILED: LegRulesAsked = {
  ...RULES,
  risk: { ...RULES.risk, trailing: { x: { type: 'pct', value: 10 }, y: { type: 'pct', value: 5 } }, timed_trailing: { start_after: '5m' } },
}

describe('each leg in the Legs tab', () => {
  it('folds its settings, closed at first, and keeps a draft through a fold', async () => {
    shown([leg({ risk: RULES, rules: STATE }), leg({ id: 2 })], false)
    const settings = screen.getByRole('button', { name: 'Settings of leg 1' })
    expect(settings).toHaveAttribute('aria-expanded', 'false')
    expect(screen.queryByRole('form', { name: 'Rules of leg 1' })).not.toBeInTheDocument()
    await userEvent.click(settings)
    expect(settings).toHaveAttribute('aria-expanded', 'true')
    const form = screen.getByRole('form', { name: 'Rules of leg 1' })
    await userEvent.clear(within(form).getByRole('textbox', { name: 'Stop' }))
    await userEvent.type(within(form).getByRole('textbox', { name: 'Stop' }), '30')
    await userEvent.click(settings)
    await userEvent.click(settings)
    expect(within(screen.getByRole('form', { name: 'Rules of leg 1' })).getByRole('textbox', { name: 'Stop' })).toHaveValue('30')
    expect(screen.queryByRole('form', { name: 'Rules of leg 2' })).not.toBeInTheDocument()
  })

  it('names a saved trail under the leg, with when it starts', () => {
    shown([leg({ risk: TRAILED, rules: STATE })], false)
    expect(screen.getByLabelText('State of leg 1')).toHaveTextContent('Trail: each 10% of premium in its favour moves the stop 5% of premium, from 5m after entry')
  })

  it('offers None first in Stop in, Target in and Steps in', async () => {
    shown([leg()], false)
    await userEvent.click(screen.getByRole('button', { name: 'Settings of leg 1' }))
    const form = screen.getByRole('form', { name: 'Rules of leg 1' })
    for (const name of ['Stop in', 'Target in', 'Steps in']) {
      const choice = within(form).getByRole('combobox', { name })
      expect(within(choice).getAllByRole('option')[0]).toHaveTextContent('None')
      expect(choice).toHaveValue('none')
    }
    expect(within(form).queryByRole('textbox', { name: 'Stop' })).not.toBeInTheDocument()
    expect(within(form).queryByRole('textbox', { name: 'Each move in my favour of' })).not.toBeInTheDocument()
  })
})

describe('the Legs tab on a candle day', () => {
  it('shows both readings of each level side by side with why both are shown', () => {
    const readings = { stop: { acted_ts: Date.UTC(2026, 10, 3, 5, 12), close_ts: null }, target: { acted_ts: null, close_ts: null } }
    shown([leg({ risk: RULES, rules: STATE, readings })], true)
    const both = screen.getByLabelText('Readings of leg 1')
    expect(within(both).getByText('High/low, worst first: hit at 10:42')).toBeInTheDocument()
    expect(within(both).getAllByText('Close: not hit')).toHaveLength(2)
    expect(screen.getByText(/a price can cross a level inside the minute and be back by its close/)).toBeInTheDocument()
  })

  it('leaves the explanation out on a day of seconds', () => {
    shown([leg({ risk: RULES, rules: STATE })], false)
    expect(screen.queryByText(/a price can cross a level inside the minute/)).not.toBeInTheDocument()
  })
})
