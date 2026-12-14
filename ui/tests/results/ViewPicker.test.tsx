import { screen, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it, vi } from 'vitest'
import type { Settings } from '../../src/api/types'
import { ViewPicker } from '../../src/results/ViewPicker'
import { json, me, renderWithClient, serve } from '../pages/admin/serve'
import { metrics } from './fixtures'

const SETTINGS: Settings = {
  slippage_pct_ppb: 15000000,
  slippage_scope: 'every_fill',
  vix: null,
  dte: null,
  weekdays: null,
  excluded_dates: null,
  regimes: null,
}
const ROW = {
  adjustment_id: 'a1',
  settings: SETTINGS,
  created_ts: 0,
  created_by: 'ann',
  metrics: { ...metrics(-1041001, 7), family_trials: 2 },
  analysis_status: 'queued',
}

function picker(view: string, items: unknown[] = [ROW]) {
  serve({
    'GET /api/v1/auth/me': me(),
    'GET /api/v1/runs/r1/adjustments': json({ current_adjustment_id: null, items }),
  })
  const onView = vi.fn()
  renderWithClient(<ViewPicker run="r1" view={view} onView={onView} />)
  return onView
}

describe('the view picker', () => {
  it('lists the base view and every adjustment with its headline numbers, marking the one shown', async () => {
    const onView = picker('base')
    const button = screen.getByRole('button', { name: 'Choose the view' })
    expect(button).toHaveTextContent('View: Base view')
    await userEvent.click(button)
    const base = screen.getByRole('menuitemradio', { name: 'Base view' })
    expect(base).toHaveAttribute('aria-checked', 'true')
    expect(base).toHaveAccessibleDescription("The strategy's own filters and slippage percentage")
    const item = await screen.findByRole('menuitemradio', {
      name: 'slippage 1.5%; no VIX rule; every DTE; every weekday',
    })
    expect(item).toHaveAttribute('aria-checked', 'false')
    expect(item).toHaveAccessibleDescription(
      'net -₹10,410.01 excl. brokerage, 7 positions, 14 legs; win rate 69.2%, drawdown ₹10,408.47, analysis queued',
    )
    await userEvent.click(item)
    expect(onView).toHaveBeenCalledWith('a1')
  })

  it('names the adjustment shown on its button, and goes back to the base view', async () => {
    const onView = picker('a1')
    const button = await screen.findByRole('button', { name: 'Choose the view' })
    await within(button).findByText('View: slippage 1.5%; no VIX rule; every DTE; every weekday')
    await userEvent.click(button)
    await userEvent.click(screen.getByRole('menuitemradio', { name: 'Base view' }))
    expect(onView).toHaveBeenCalledWith('base')
  })

  it('names no analysis of an adjustment whose analysis was removed', async () => {
    picker('base', [{ ...ROW, analysis_status: null }])
    await userEvent.click(screen.getByRole('button', { name: 'Choose the view' }))
    expect(await screen.findByRole('menuitemradio', { name: /^slippage/ })).toHaveAccessibleDescription(
      'net -₹10,410.01 excl. brokerage, 7 positions, 14 legs; win rate 69.2%, drawdown ₹10,408.47',
    )
  })

  it("names no brokerage basis when the view's brokerage was charged in full", async () => {
    picker('base', [{ ...ROW, analysis_status: null, metrics: { ...metrics(-1041001, 7, []), family_trials: 2 } }])
    await userEvent.click(screen.getByRole('button', { name: 'Choose the view' }))
    expect(await screen.findByRole('menuitemradio', { name: /^slippage/ })).toHaveAccessibleDescription(
      'net -₹10,410.01, 7 positions, 14 legs; win rate 69.2%, drawdown ₹10,408.47',
    )
  })

  it('says one trade in the singular', async () => {
    picker('base', [{ ...ROW, metrics: { ...metrics(-1041001, 1), family_trials: 1 } }])
    await userEvent.click(screen.getByRole('button', { name: 'Choose the view' }))
    expect(await screen.findByRole('menuitemradio', { name: /^slippage/ })).toHaveAccessibleDescription(
      /^net -₹10,410\.01 excl\. brokerage, 1 position, 2 legs;/,
    )
  })
})
