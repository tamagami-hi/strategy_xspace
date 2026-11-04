import { screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it, vi } from 'vitest'
import { AdjustmentsPanel, settingsText } from '../../src/results/AdjustmentsPanel'
import { changes, json, me, renderWithClient, serve } from '../pages/admin/serve'
import { metrics } from './fixtures'

const ADJUSTMENTS = '/api/v1/runs/r1/adjustments'
const APPLIED = {
  adjustment_id: 'a1',
  settings: { slippage_pct_ppb: 15000000, slippage_scope: 'every_fill', vix: null, dte: null, weekdays: null },
  metrics: { ...metrics(-1041001, 7), family_trials: 2 },
  trial_recorded: true,
}

function panel(onView = vi.fn(), readOnly = false) {
  renderWithClient(<AdjustmentsPanel run="r1" view="base" onView={onView} readOnly={readOnly} />)
  return onView
}

describe('the adjustments panel', () => {
  it("posts data-model §2's settings: the slippage percentage, a VIX rule, the DTE and weekdays kept", async () => {
    const sent = serve({
      'GET /api/v1/auth/me': me(),
      [`GET ${ADJUSTMENTS}`]: json({ current_adjustment_id: null, items: [] }),
      [`POST ${ADJUSTMENTS}`]: json(APPLIED, 201),
    })
    const onView = panel()
    await userEvent.type(screen.getByLabelText('Slippage %'), '1.5')
    await userEvent.selectOptions(screen.getByLabelText('Slippage on'), 'exit_only')
    await userEvent.selectOptions(screen.getByLabelText('VIX rule'), 'above')
    await userEvent.type(screen.getByLabelText('India VIX'), '14')
    await userEvent.selectOptions(screen.getByLabelText('VIX at'), 'day_open')
    const dte = screen.getByRole('group', { name: 'Keep DTE' })
    await userEvent.click(within(dte).getByLabelText('6'))
    await userEvent.click(within(dte).getByLabelText('5'))
    await userEvent.click(within(screen.getByRole('group', { name: 'Keep weekdays' })).getByLabelText('fri'))
    await userEvent.click(screen.getByRole('button', { name: 'Apply' }))
    await waitFor(() => expect(onView).toHaveBeenCalledWith('a1'))
    expect(changes(sent)).toEqual([
      {
        method: 'POST',
        path: ADJUSTMENTS,
        csrf: 'the-csrf',
        body: {
          settings: {
            slippage_scope: 'exit_only',
            vix: { op: 'above', value_x100: 1400, at: 'day_open' },
            dte: [0, 1, 2, 3, 4],
            weekdays: ['mon', 'tue', 'wed', 'thu'],
            excluded_dates: null,
            slippage_pct: '1.5',
          },
        },
      },
    ])
    expect(screen.getByText("Recorded one more trial of the strategy's family: 2 trials")).toBeInTheDocument()
  })

  it('leaves out what is not set, and says when settings were applied before', async () => {
    const sent = serve({
      'GET /api/v1/auth/me': me(),
      [`GET ${ADJUSTMENTS}`]: json({ current_adjustment_id: null, items: [] }),
      [`POST ${ADJUSTMENTS}`]: json({ ...APPLIED, trial_recorded: false }),
    })
    panel()
    await userEvent.click(screen.getByRole('button', { name: 'Apply' }))
    expect(
      await screen.findByText('These settings were applied before: no trial is recorded, and the view switches to them'),
    ).toBeInTheDocument()
    expect(changes(sent)[0].body).toEqual({
      settings: { slippage_scope: 'every_fill', vix: null, dte: null, weekdays: null, excluded_dates: null },
    })
  })

  it('refuses a VIX value that is no number before sending, and shows a refusal', async () => {
    const sent = serve({
      'GET /api/v1/auth/me': me(),
      [`GET ${ADJUSTMENTS}`]: json({ current_adjustment_id: null, items: [] }),
      [`POST ${ADJUSTMENTS}`]: json({ error: { code: 'conflict', message: 'the run is not done' } }, 409),
    })
    panel()
    await userEvent.selectOptions(screen.getByLabelText('VIX rule'), 'below')
    await userEvent.type(screen.getByLabelText('India VIX'), 'high')
    await userEvent.click(screen.getByRole('button', { name: 'Apply' }))
    expect(await screen.findByRole('alert')).toHaveTextContent('Type India VIX as a number')
    expect(changes(sent)).toEqual([])
    await userEvent.clear(screen.getByLabelText('India VIX'))
    await userEvent.type(screen.getByLabelText('India VIX'), '18.25')
    await userEvent.click(screen.getByRole('button', { name: 'Apply' }))
    await waitFor(() => expect(screen.getByRole('alert')).toHaveTextContent('the run is not done'))
  })

  it("lists the run's adjustments to switch between, read-only for a grantee", async () => {
    serve({
      'GET /api/v1/auth/me': me(),
      [`GET ${ADJUSTMENTS}`]: json({
        current_adjustment_id: 'a1',
        items: [{ adjustment_id: 'a1', settings: APPLIED.settings, created_ts: 0, created_by: 'ann', metrics: APPLIED.metrics }],
      }),
    })
    const onView = panel(vi.fn(), true)
    const item = await screen.findByRole('button', { name: 'slippage 1.5%; no VIX rule; every DTE; every weekday' })
    expect(screen.getByText('net -₹10,410.01, 7 trades')).toBeInTheDocument()
    expect(screen.queryByRole('button', { name: 'Apply' })).not.toBeInTheDocument()
    await userEvent.click(item)
    expect(onView).toHaveBeenCalledWith('a1')
    await userEvent.click(screen.getByRole('button', { name: 'Base view' }))
    expect(onView).toHaveBeenLastCalledWith('base')
    expect(
      settingsText({
        slippage_pct_ppb: null,
        slippage_scope: 'every_fill',
        vix: { op: 'below', value_x100: 1825, at: 'entry' },
        dte: [0],
        weekdays: ['thu'],
        excluded_dates: null,
        regimes: null,
      }),
    ).toBe('slippage unset; VIX below 18.25; DTE 0; thu')
  })
})
