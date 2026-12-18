import { fireEvent, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { afterEach, describe, expect, it, vi } from 'vitest'
import { CATALOGUE } from '../../builder/catalogue'
import { json } from '../admin/serve'
import { renderAt } from '../../support/routed'
import { RANGE, SETUP, strategyRoutes } from './setupFixtures'

const DAY = { in_store: false, seconds: 23140, expiry: null, schema_version: 2, axis_trusted: true }

async function opened() {
  renderAt(SETUP, {
    ...strategyRoutes(),
    [`GET /api/v1/market/underlyings${RANGE}`]: json(CATALOGUE),
    'GET /api/v1/market/days?source=index:NIFTY': json({ days: [{ ...DAY, date: '2026-10-19' }] }),
  })
  await waitFor(() => expect(screen.getByRole('button', { name: 'Start' })).toBeEnabled())
  return within(screen.getByRole('navigation', { name: 'Sections' }))
}

afterEach(() => {
  vi.restoreAllMocks()
})

describe('run setup: the section index', () => {
  it('lists the sections with their marks and jumps to one', async () => {
    const scrolled = vi.fn()
    Element.prototype.scrollIntoView = scrolled
    const index = await opened()
    expect(index.getAllByRole('button').map((each) => each.getAttribute('aria-label'))).toEqual([
      'The data, done',
      'The range, done',
      'Per second, done',
      'The run, done',
      'The benchmark, nothing set',
      'The base view, done',
    ])
    await userEvent.click(index.getByRole('button', { name: 'The base view, done' }))
    expect(scrolled.mock.contexts[0]).toBe(screen.getByRole('group', { name: 'The base view' }))
    expect(screen.getByRole('group', { name: 'The base view' })).toHaveFocus()
  })

  it('marks what is wrong in the range, the run and the benchmark', async () => {
    const index = await opened()
    fireEvent.change(screen.getByLabelText('From'), { target: { value: '2026-10-29' } })
    expect(await index.findByRole('button', { name: 'The range, has a problem' })).toBeInTheDocument()
    await userEvent.type(screen.getByLabelText('Capital, ₹'), 'lots')
    expect(index.getByRole('button', { name: 'The run, has a problem' })).toBeInTheDocument()
    await userEvent.type(screen.getByLabelText('Benchmark Sharpe, annualised'), '1.5')
    expect(index.getByRole('button', { name: 'The benchmark, done' })).toBeInTheDocument()
    await userEvent.clear(screen.getByLabelText('Benchmark Sharpe, annualised'))
    await userEvent.type(screen.getByLabelText('Benchmark Sharpe, annualised'), 'high')
    expect(index.getByRole('button', { name: 'The benchmark, has a problem' })).toBeInTheDocument()
  })
})

describe("run setup: the archive's calendar", () => {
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
