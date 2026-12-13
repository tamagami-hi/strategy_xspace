import { screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it, vi } from 'vitest'
import type { PaiseAlert } from '../../src/api/types/book'
import { json, type Sent } from '../pages/admin/serve'
import { at } from '../replay/fixtures'
import { bookOf, leg, simRoutes, simState, simulate } from './page'

vi.mock('lightweight-charts', async () => (await import('../replay/lightweightCharts')).fakeCharts())

function alert(overrides: Partial<PaiseAlert> = {}): PaiseAlert {
  return { id: 1, kind: 'stop_loss', set_ts: at(0), watching: 'falling', fired_ts: null, level_paise: 50_000, fired_paise: null, ...overrides }
}

function alertsSent(sent: Sent[]) {
  return sent.filter((each) => each.path.includes('/alerts')).map(({ method, path, body }) => ({ method, path, body }))
}

async function showAlerts() {
  await userEvent.click(await screen.findByRole('tab', { name: 'Alerts' }))
  return screen.findByRole('form', { name: 'Add an alert' })
}

describe('the simulator alerts', () => {
  it('adds an alert only at the level typed, in paise for a rupee level and as a number for delta, and a delta or underlying alert only once its direction is chosen (PRJ-18)', async () => {
    const routes = simRoutes({ 'POST /api/v1/replays/r1/alerts': json(alert({ kind: 'target', level_paise: 100_050 }), 201) })
    const { sent } = await simulate(routes)
    const form = await showAlerts()
    const add = within(form).getByRole('button', { name: 'Add' })
    expect(add).toBeDisabled()
    await userEvent.selectOptions(within(form).getByRole('combobox', { name: 'Alert on' }), 'Target on the MTM')
    await userEvent.type(within(form).getByRole('textbox', { name: 'Level in ₹' }), '1000.50')
    await userEvent.click(add)
    expect(within(form).queryByRole('combobox', { name: 'Direction' })).not.toBeInTheDocument()
    await userEvent.selectOptions(within(form).getByRole('combobox', { name: 'Alert on' }), 'Delta')
    await userEvent.type(within(form).getByRole('textbox', { name: 'Level' }), '-0.25')
    const direction = within(form).getByRole('combobox', { name: 'Direction' })
    expect(direction).toHaveValue('')
    expect(within(form).getByRole('button', { name: 'Add' })).toBeDisabled()
    await userEvent.selectOptions(direction, 'Crosses below')
    await userEvent.click(within(form).getByRole('button', { name: 'Add' }))
    await userEvent.selectOptions(within(form).getByRole('combobox', { name: 'Alert on' }), 'The underlying')
    await userEvent.type(within(form).getByRole('textbox', { name: 'Level in ₹' }), '24600')
    expect(within(form).getByRole('button', { name: 'Add' })).toBeDisabled()
    await userEvent.selectOptions(within(form).getByRole('combobox', { name: 'Direction' }), 'Crosses above')
    await userEvent.click(within(form).getByRole('button', { name: 'Add' }))
    await waitFor(() =>
      expect(alertsSent(sent)).toEqual([
        { method: 'POST', path: '/api/v1/replays/r1/alerts', body: { kind: 'target', level_paise: 100_050 } },
        { method: 'POST', path: '/api/v1/replays/r1/alerts', body: { kind: 'delta', level: -0.25, crosses: 'below' } },
        { method: 'POST', path: '/api/v1/replays/r1/alerts', body: { kind: 'underlying', level_paise: 2_460_000, crosses: 'above' } },
      ]),
    )
  })

  it('lists each alert with what it watches, and edits one that has not fired to a new level', async () => {
    const fired = alert({ id: 2, kind: 'underlying', watching: 'rising', crosses: 'above', level_paise: 2_460_000, fired_ts: at(30), fired_paise: 2_460_100 })
    const armed = alert({ id: 3, kind: 'underlying', watching: null, crosses: 'below', level_paise: 2_450_000 })
    const routes = simRoutes({ 'PUT /api/v1/replays/r1/alerts/1': json(alert({ level_paise: 80_000 })) })
    const { sent, send } = await simulate(routes)
    send(['state', simState(60, undefined, { alerts: [alert(), fired, armed] })])
    await showAlerts()
    const list = screen.getByRole('list', { name: 'Alerts' })
    const lines = within(list).getAllByRole('listitem')
    expect(lines[0]).toHaveTextContent('Stop-loss on the MTM at ₹500.00')
    expect(lines[0]).toHaveTextContent('Waiting')
    expect(lines[1]).toHaveTextContent('NIFTY crosses above ₹24,600.00')
    expect(lines[1]).toHaveTextContent('Fired at 09:15:30 at ₹24,601.00')
    expect(within(lines[1]).queryByRole('button', { name: 'Edit alert 2' })).not.toBeInTheDocument()
    expect(lines[2]).toHaveTextContent('NIFTY crosses below ₹24,500.00')
    expect(lines[2]).toHaveTextContent('Waiting for a known value above the level')
    await userEvent.click(within(lines[0]).getByRole('button', { name: 'Edit alert 1' }))
    const form = screen.getByRole('form', { name: 'Edit alert 1' })
    const level = within(form).getByRole('textbox', { name: 'Level in ₹' })
    expect(level).toHaveValue('500')
    await userEvent.clear(level)
    expect(within(form).getByRole('button', { name: 'Save' })).toBeDisabled()
    await userEvent.type(level, '800')
    await userEvent.click(within(form).getByRole('button', { name: 'Save' }))
    await waitFor(() =>
      expect(alertsSent(sent)).toEqual([{ method: 'PUT', path: '/api/v1/replays/r1/alerts/1', body: { kind: 'stop_loss', level_paise: 80_000 } }]),
    )
  })

  it('says why an alert was refused, in the server words', async () => {
    const refused = json({ error: { code: 'alert_refused', message: 'alert 1 fired at 09:15:30 and stays as it fired' } }, 422)
    const { send } = await simulate(simRoutes({ 'PUT /api/v1/replays/r1/alerts/1': refused }))
    send(['state', simState(60, undefined, { alerts: [alert()] })])
    await showAlerts()
    await userEvent.click(screen.getByRole('button', { name: 'Edit alert 1' }))
    await userEvent.click(screen.getByRole('button', { name: 'Save' }))
    expect(await screen.findByRole('alert')).toHaveTextContent('alert 1 fired at 09:15:30 and stays as it fired')
  })

  it('removes an alert that has not fired', async () => {
    const { sent, send } = await simulate(simRoutes({ 'DELETE /api/v1/replays/r1/alerts/1': () => new Response(null, { status: 204 }) }))
    send(['state', simState(60, undefined, { alerts: [alert()] })])
    await showAlerts()
    await userEvent.click(screen.getByRole('button', { name: 'Remove alert 1' }))
    await waitFor(() => expect(alertsSent(sent)).toEqual([{ method: 'DELETE', path: '/api/v1/replays/r1/alerts/1', body: undefined }]))
  })

  it('lists each fired alert in Activity with its second, among the trades', async () => {
    const target = alert({ id: 1, kind: 'target', watching: 'rising', level_paise: 100_000, fired_ts: at(90), fired_paise: 100_500 })
    const delta = { id: 2, kind: 'delta' as const, set_ts: at(0), watching: 'falling' as const, crosses: 'below' as const, fired_ts: at(150), level: -0.5, fired_delta: -0.512 }
    const waiting = alert({ id: 3 })
    const { send } = await simulate()
    send(['state', simState(180, bookOf(180, [leg({ entry_ts: at(60) })]), { alerts: [target, delta, waiting] })])
    await userEvent.click(await screen.findByRole('tab', { name: 'Activity' }))
    const list = await screen.findByRole('list', { name: 'Activity' })
    const lines = within(list).getAllByRole('listitem').map((item) => item.textContent)
    expect(lines).toEqual([
      '09:16:00Sold 1 lot of NIFTY 25,000 CE 2026-11-03 at ₹101.70',
      '09:16:30Alert 1 fired: the MTM reached its target of ₹1,000.00, at ₹1,005.00',
      '09:17:30Alert 2 fired: the book’s delta crossed below -0.50, at -0.51',
    ])
  })

  it('edits a delta alert with its direction as set, and sends a new one chosen (PRJ-18)', async () => {
    const delta = { id: 4, kind: 'delta' as const, set_ts: at(0), watching: 'rising' as const, crosses: 'above' as const, fired_ts: null, level: 0.5, fired_delta: null }
    const routes = simRoutes({ 'PUT /api/v1/replays/r1/alerts/4': json({ ...delta, crosses: 'below' }) })
    const { sent, send } = await simulate(routes)
    send(['state', simState(60, undefined, { alerts: [delta] })])
    await showAlerts()
    await userEvent.click(screen.getByRole('button', { name: 'Edit alert 4' }))
    const form = screen.getByRole('form', { name: 'Edit alert 4' })
    const direction = within(form).getByRole('combobox', { name: 'Direction' })
    expect(direction).toHaveValue('above')
    await userEvent.selectOptions(direction, 'Crosses below')
    await userEvent.click(within(form).getByRole('button', { name: 'Save' }))
    await waitFor(() =>
      expect(alertsSent(sent)).toEqual([{ method: 'PUT', path: '/api/v1/replays/r1/alerts/4', body: { kind: 'delta', level: 0.5, crosses: 'below' } }]),
    )
  })
})
