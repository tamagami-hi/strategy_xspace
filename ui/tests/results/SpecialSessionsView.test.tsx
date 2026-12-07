import { screen, waitFor } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it, vi } from 'vitest'
import type { Settings } from '../../src/api/types'
import { AdjustmentsPanel } from '../../src/results/AdjustmentsPanel'
import { NO_SPECIAL_SESSION, baseSettings, settingsText } from '../../src/results/panelState'
import { ViewPicker } from '../../src/results/ViewPicker'
import { changes, json, me, renderWithClient, serve } from '../pages/admin/serve'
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
const LEFT_OUT = {
  adjustment_id: 'a2',
  settings: NONE,
  special_sessions: 'leave_out',
  created_ts: 0,
  created_by: 'ann',
  metrics: { ...metrics(-1041001, 7), family_trials: 2 },
  analysis_status: 'queued',
}

function routes(items: unknown[] = []) {
  return serve({
    'GET /api/v1/auth/me': me(),
    [`GET ${ADJUSTMENTS}`]: json({ current_adjustment_id: null, items }),
    'GET /api/v1/runs/r1/daily?adjustment=base': json({ view: 'base', days: [] }),
    [`POST ${ADJUSTMENTS}`]: json({ ...LEFT_OUT, trial_recorded: true, analysis_id: null }, 201),
  })
}

function panel(view = 'base', base: Settings = NONE, strategyType = 'intraday') {
  const onView = vi.fn()
  renderWithClient(
    <AdjustmentsPanel
      run="r1"
      view={view}
      onView={onView}
      base={base}
      strategyType={strategyType}
      trials={{ count: 1, exact: false }}
    />,
  )
  return onView
}

describe('special sessions in a view', () => {
  it('leaves special sessions out beside the settings, never inside them', async () => {
    const sent = routes()
    const onView = panel()
    const choice = screen.getByLabelText('Special sessions')
    expect(choice).toHaveValue('include')
    await userEvent.selectOptions(choice, 'leave_out')
    expect(screen.getByText(/This records a new trial/)).toBeInTheDocument()
    await userEvent.click(screen.getByRole('button', { name: 'Apply' }))
    await waitFor(() => expect(onView).toHaveBeenCalledWith('a2'))
    expect(changes(sent).map((each) => each.body)).toEqual([
      {
        settings: { slippage_scope: 'every_fill', vix: null, dte: null, weekdays: null, excluded_dates: null, regimes: null },
        special_sessions: 'leave_out',
      },
    ])
  })

  it("seeds a view's own choice and knows the view is already on the run", async () => {
    routes([LEFT_OUT])
    panel('a2', { ...NONE, slippage_pct_ppb: 5000000 })
    expect(await screen.findByLabelText('Special sessions')).toHaveValue('leave_out')
    expect(screen.getByText(/already on this run/)).toBeInTheDocument()
    await userEvent.selectOptions(screen.getByLabelText('Special sessions'), 'include')
    expect(screen.getByText(/This records a new trial/)).toBeInTheDocument()
  })

  it("reads the base view's choice from the run", () => {
    const detail = { base_view: { filters: { dte: null, weekdays: null, vix: null }, slippage: { pct_of_premium: null } } }
    expect(baseSettings({ ...detail, special_sessions: 'leave_out' }).special_sessions).toBe('leave_out')
    expect(baseSettings(detail).special_sessions).toBe('include')
  })

  it('offers no choice where the filters ran inside the test', () => {
    routes()
    panel('base', NONE, 'positional')
    expect(screen.queryByLabelText('Special sessions')).not.toBeInTheDocument()
  })

  it('names a view that leaves special sessions out', async () => {
    expect(settingsText({ ...NONE, special_sessions: 'leave_out' })).toContain('special sessions left out')
    expect(settingsText(NONE)).not.toContain('special sessions')
    serve({ 'GET /api/v1/auth/me': me(), [`GET ${ADJUSTMENTS}`]: json({ current_adjustment_id: null, items: [LEFT_OUT] }) })
    renderWithClient(<ViewPicker run="r1" view="a2" onView={vi.fn()} />)
    expect(await screen.findByText(/special sessions left out/)).toBeInTheDocument()
  })

  it('names a leave-out view that removed no day by what it removed', async () => {
    const leaveOut: Settings = { ...NONE, special_sessions: 'leave_out' }
    expect(settingsText(leaveOut, [NO_SPECIAL_SESSION])).toContain(NO_SPECIAL_SESSION)
    expect(settingsText(leaveOut, [NO_SPECIAL_SESSION])).not.toContain('special sessions left out')
    expect(settingsText(NONE, [NO_SPECIAL_SESSION])).not.toContain('special session')
    const removedNone = { ...LEFT_OUT, metrics: { ...metrics(-1041001, 7, [NO_SPECIAL_SESSION]), family_trials: 2 } }
    serve({ 'GET /api/v1/auth/me': me(), [`GET ${ADJUSTMENTS}`]: json({ current_adjustment_id: null, items: [removedNone] }) })
    renderWithClient(<ViewPicker run="r1" view="a2" onView={vi.fn()} />)
    expect(await screen.findByText(/View: .*no special session in the run to leave out/)).toBeInTheDocument()
    expect(screen.queryByText(/special sessions left out/)).not.toBeInTheDocument()
  })
})
