import { screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it } from 'vitest'
import { straddle, toDocument } from '../../src/builder/draft'
import { changes, json } from '../pages/admin/serve'
import { renderAt } from '../support/routed'
import { CATALOGUE } from './catalogue'

const VALIDATE = '/api/v1/strategies/validate'
const STRATEGIES = '/api/v1/strategies'

function preview() {
  return JSON.parse(screen.getByLabelText('The document as JSON').textContent ?? '{}')
}

describe('the strategy builder', () => {
  it('validates the straddle it starts from and lists the warnings', async () => {
    const { sent } = renderAt('/strategies/new', {
      'GET /api/v1/market/underlyings': json(CATALOGUE),
      [`POST ${VALIDATE}`]: json({
        valid: true,
        warnings: [{ code: 'W_SLIPPAGE_UNSET', path: '/slippage/pct_of_premium', message: 'the slippage percentage is unset' }],
      }),
    })
    await screen.findAllByRole('radio', { name: 'NIFTY' })
    await userEvent.click(screen.getByRole('button', { name: 'Validate' }))
    expect(await screen.findByRole('status')).toHaveTextContent('W_SLIPPAGE_UNSET: the slippage percentage is unset')
    expect(changes(sent)).toEqual([
      { method: 'POST', path: VALIDATE, csrf: 'the-csrf', body: { spec: toDocument(straddle()) } },
    ])
  })

  it('switches the entry between a time and a range, and a waiting leg switches it to a range', async () => {
    renderAt('/strategies/new', { 'GET /api/v1/market/underlyings': json(CATALOGUE) })
    await screen.findAllByRole('radio', { name: 'NIFTY' })
    expect(preview().timing.entry).toEqual({ at: '09:20:00' })
    await userEvent.click(screen.getByRole('radio', { name: 'Within a range' }))
    expect(preview().timing.entry).toEqual({ between: ['09:20:00', '09:30:00'] })
    await userEvent.click(screen.getByRole('radio', { name: 'At a time' }))
    const first = screen.getByRole('group', { name: 'Leg 1' })
    await userEvent.selectOptions(within(first).getByLabelText('Momentum'), 'pct_up')
    await userEvent.type(within(first).getByLabelText('Momentum value'), '10')
    expect(preview().timing.entry).toEqual({ between: ['09:20:00', '09:30:00'] })
    expect(preview().legs[0].momentum).toEqual({ type: 'pct_up', value: 10 })
  })

  it("marks the section each refused path belongs to and shows the server's message", async () => {
    renderAt('/strategies/new', {
      'GET /api/v1/market/underlyings': json(CATALOGUE),
      [`POST ${VALIDATE}`]: json(
        {
          error: {
            code: 'validation_failed',
            message: 'the strategy document is refused',
            details: [{ path: '/timing/entry', problem: 'E_ENTRY_WINDOW', message: 'a waiting entry needs a range' }],
          },
        },
        400,
      ),
    })
    await screen.findAllByRole('radio', { name: 'NIFTY' })
    await userEvent.click(screen.getByRole('button', { name: 'Validate' }))
    const timing = await screen.findByRole('list', { name: 'Timing: problems' })
    expect(timing).toHaveTextContent('/timing/entry: a waiting entry needs a range')
    expect(screen.getByRole('alert')).toHaveTextContent('the strategy document is refused')
    expect(screen.queryByRole('list', { name: 'Legs: problems' })).not.toBeInTheDocument()
  })

  it('saves the document as version 1 with its name and goes to its run setup', async () => {
    const { sent, router } = renderAt('/strategies/new', {
      'GET /api/v1/market/underlyings': json(CATALOGUE),
      [`POST ${STRATEGIES}`]: json({ id: 's1', version: 1 }, 201),
    })
    await screen.findAllByRole('radio', { name: 'NIFTY' })
    const name = screen.getByLabelText('Name')
    await userEvent.clear(name)
    await userEvent.type(name, 'my straddle')
    await userEvent.type(screen.getByLabelText('Slippage, % of premium'), '0.5')
    await userEvent.click(screen.getByRole('button', { name: 'Add a leg' }))
    expect(preview().legs).toHaveLength(3)
    await userEvent.click(screen.getByRole('button', { name: 'Remove leg 3' }))
    await userEvent.click(screen.getByRole('button', { name: 'Save as version 1' }))
    await waitFor(() => expect(router.state.location.pathname).toBe('/runs/new'))
    expect(router.state.location.search).toEqual({ strategy: 's1', version: 1 })
    const spec = { ...toDocument({ ...straddle(), name: 'my straddle', slippage: '0.5' }) }
    expect(changes(sent)).toEqual([
      { method: 'POST', path: STRATEGIES, csrf: 'the-csrf', body: { name: 'my straddle', description: '', spec } },
    ])
  })
})
