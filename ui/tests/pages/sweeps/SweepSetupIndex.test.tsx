import { screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { afterEach, describe, expect, it, vi } from 'vitest'
import { CATALOGUE } from '../../builder/catalogue'
import { json } from '../admin/serve'
import { EQUITY_LEG, RANGE, strategyRoutes, withInstrument } from '../runs/setupFixtures'
import { renderAt } from '../../support/routed'
import { PARAMETERS } from './fixtures'

const SETUP = '/sweeps/new?strategy=s1&version=1'
const LIFETIME = 'GET /api/v1/sweeps?strategy_id=s1&limit=1'
const DAY = { in_store: false, seconds: 23140, expiry: null, schema_version: 2, axis_trusted: true }

function routes(spec: object = { parameters: PARAMETERS }) {
  return {
    ...strategyRoutes(spec),
    [`GET /api/v1/market/underlyings${RANGE}`]: json(CATALOGUE),
    [LIFETIME]: json({ items: [{ lifetime_trials: 42 }], next_cursor: null, total: 1 }),
    'GET /api/v1/market/days?source=index:NIFTY': json({ days: [{ ...DAY, date: '2026-10-19' }] }),
  }
}

async function opened(served: Record<string, unknown> = routes()) {
  renderAt(SETUP, served as ReturnType<typeof routes>)
  await screen.findByRole('table', { name: 'The parameters' })
  return within(screen.getByRole('navigation', { name: 'Sections' }))
}

function marks(index: ReturnType<typeof within>) {
  return index.getAllByRole('button').map((each: HTMLElement) => each.getAttribute('aria-label'))
}

afterEach(() => {
  vi.restoreAllMocks()
})

describe('sweep setup: the section index', () => {
  it('lists the sections in page order with their marks, the objective still to choose', async () => {
    const index = await opened()
    await waitFor(() =>
      expect(marks(index)).toEqual([
        'The data, done',
        'The range, done',
        'Per second, done',
        'The run, done',
        'The base view, done',
        'The parameters, done',
        'The search, has a problem',
        'Walk-forward, nothing set',
      ]),
    )
    await userEvent.selectOptions(screen.getByLabelText('Objective'), 'net_pnl')
    expect(index.getByRole('button', { name: 'The search, done' })).toBeInTheDocument()
  })

  it('jumps to a section and gives it the focus', async () => {
    const scrolled = vi.fn()
    Element.prototype.scrollIntoView = scrolled
    const index = await opened()
    await userEvent.click(index.getByRole('button', { name: /^Walk-forward/ }))
    const target = screen.getByRole('group', { name: 'Walk-forward' })
    expect(scrolled.mock.contexts[0]).toBe(target)
    expect(target).toHaveFocus()
  })

  it('marks the parameters wrong when none of them varies', async () => {
    const index = await opened(routes({ parameters: { lots: { value: 1, sweep: null } } }))
    expect(index.getByRole('button', { name: 'The parameters, has a problem' })).toBeInTheDocument()
  })

  it('marks a random search without its samples, and walk-forward until its windows are whole', async () => {
    const index = await opened()
    await userEvent.selectOptions(screen.getByLabelText('Objective'), 'net_pnl')
    await userEvent.click(screen.getByRole('radio', { name: 'random' }))
    expect(index.getByRole('button', { name: 'The search, has a problem' })).toBeInTheDocument()
    await userEvent.type(screen.getByLabelText('Samples'), '5')
    expect(index.getByRole('button', { name: 'The search, done' })).toBeInTheDocument()
    await userEvent.click(screen.getByRole('checkbox', { name: 'Walk-forward' }))
    expect(index.getByRole('button', { name: 'Walk-forward, has a problem' })).toBeInTheDocument()
    await userEvent.type(screen.getByLabelText('In-sample days'), '4')
    await userEvent.type(screen.getByLabelText('Out-of-sample days'), '2')
    await userEvent.type(screen.getByLabelText('Step days'), '1')
    await userEvent.click(screen.getByRole('radio', { name: 'anchored' }))
    expect(index.getByRole('button', { name: 'Walk-forward, done' })).toBeInTheDocument()
  })

  it('adds the DTE question after the base view, as run setup does, warned until it is answered', async () => {
    const catalogue = withInstrument('RELIANCE', { instrument: 'equity', source: 'STOCKS' })
    const spec = {
      parameters: PARAMETERS,
      underlying: { type: 'stock', symbol: 'RELIANCE' },
      legs: [EQUITY_LEG],
      filters: { dte: [0], weekdays: null, vix: null, excluded_dates: null },
    }
    const index = await opened({
      ...routes(spec),
      'GET /api/v1/market/underlyings': json(catalogue),
      [`GET /api/v1/market/underlyings${RANGE}`]: json(catalogue),
    })
    expect(await index.findByRole('button', { name: 'The DTE filter, has a warning' })).toBeInTheDocument()
    expect(marks(index).slice(4, 7)).toEqual(['The base view, done', 'The DTE filter, has a warning', 'The parameters, done'])
    await userEvent.click(screen.getByRole('button', { name: 'Continue without the DTE filter' }))
    expect(index.getByRole('button', { name: 'The DTE filter, done' })).toBeInTheDocument()
  })
})

describe('sweep setup: the page', () => {
  it("heads the page with the strategy and version, the lifetime warning in the search's section", async () => {
    await opened()
    expect(screen.getByRole('heading', { level: 1, name: 'Sweep straddle, version 1' })).toBeInTheDocument()
    const search = within(screen.getByRole('group', { name: 'The search' }))
    expect(
      await search.findByText('This strategy has 42 trials in its lifetime; the deflated Sharpe ratio will count every one, and these too'),
    ).toBeInTheDocument()
  })

  it('keeps the month calendars folded under Show the calendar, the day count in view', async () => {
    await opened()
    const range = within(screen.getByRole('group', { name: 'Per second' }))
    expect(await range.findByText(/^INDICES\/NIFTY: 1 day/)).toBeVisible()
    const fold = range.getByRole('button', { name: 'Show the calendar' })
    expect(fold).toHaveAttribute('aria-expanded', 'false')
    expect(range.queryByRole('table', { name: 'October 2026' })).not.toBeInTheDocument()
    await userEvent.click(fold)
    expect(fold).toHaveAttribute('aria-expanded', 'true')
    expect(range.getByRole('table', { name: 'October 2026' })).toBeVisible()
  })
})
