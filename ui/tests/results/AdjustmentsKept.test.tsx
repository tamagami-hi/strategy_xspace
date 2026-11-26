import { screen, waitFor } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it, vi } from 'vitest'
import type { Settings } from '../../src/api/types'
import { AdjustmentsPanel } from '../../src/results/AdjustmentsPanel'
import { json, me, renderWithClient, serve } from '../pages/admin/serve'
import { metrics } from './fixtures'

const ADJUSTMENTS = '/api/v1/runs/r1/adjustments'
const NONE: Settings = {
  slippage_pct_ppb: null,
  slippage_scope: 'every_fill',
  vix: null,
  dte: null,
  weekdays: null,
  excluded_dates: null,
  regimes: null,
}
const APPLIED = {
  adjustment_id: 'a1',
  settings: { ...NONE, slippage_pct_ppb: 15000000 },
  metrics: { ...metrics(-1041001, 7), family_trials: 2 },
  trial_recorded: true,
}

function routes() {
  serve({
    'GET /api/v1/auth/me': me(),
    [`GET ${ADJUSTMENTS}`]: json({ current_adjustment_id: null, items: [] }),
    'GET /api/v1/runs/r1/daily?adjustment=base': json({ view: 'base', days: [] }),
    [`POST ${ADJUSTMENTS}`]: json(APPLIED, 201),
  })
}

function panel() {
  const onView = vi.fn()
  const shown = renderWithClient(
    <AdjustmentsPanel run="r1" view="base" onView={onView} base={NONE} strategyType="intraday" trials={{ count: 1, exact: false }} />,
  )
  return { onView, shown }
}

describe('the adjustments panel keeps what was typed in it', () => {
  it('shows the settings half typed when it opens again', async () => {
    routes()
    const { shown } = panel()
    await userEvent.type(screen.getByLabelText('Slippage %'), '1.5')
    shown.unmount()
    panel()
    expect(screen.getByLabelText('Slippage %')).toHaveValue('1.5')
  })

  it('starts again from the view its settings were applied from', async () => {
    routes()
    const { onView, shown } = panel()
    await userEvent.type(screen.getByLabelText('Slippage %'), '1.5')
    await userEvent.click(screen.getByRole('button', { name: 'Apply' }))
    await waitFor(() => expect(onView).toHaveBeenCalledWith('a1'))
    shown.unmount()
    panel()
    expect(screen.getByLabelText('Slippage %')).toHaveValue('')
  })
})
