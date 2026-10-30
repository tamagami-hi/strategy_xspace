import { fireEvent, screen } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it } from 'vitest'
import { AdminCostsPage } from '../../../src/pages/admin/AdminCostsPage'
import { changes, json, me, renderWithClient, serve } from './serve'
const PLANS = '/api/v1/admin/brokerage-plans'
const plan = (id: number, name: string, verified: boolean) => ({
  id,
  name,
  instrument_kind: 'index_option',
  per_order_paise: 2000,
  pct: '0.03',
  pct_ppb: 300_000,
  cap_paise: null,
  effective_from: '2026-01-01',
  source: 'entered by admin',
  verified,
  verified_ts: null,
  note: '',
})
describe('AdminCostsPage', () => {
  it('enters a plan with paise as numbers and the percentage as typed', async () => {
    const sent = serve({
      'GET /api/v1/auth/me': me(),
      [`GET ${PLANS}`]: json({ items: [] }),
      [`POST ${PLANS}`]: json(plan(4, 'flat 20', false), 201),
    })
    renderWithClient(<AdminCostsPage />)
    await userEvent.type(screen.getByLabelText('Name'), 'flat 20')
    await userEvent.type(screen.getByLabelText('Per order, paise'), '2000')
    await userEvent.type(screen.getByLabelText('Percentage of turnover, %'), '0.03')
    fireEvent.change(screen.getByLabelText('From'), { target: { value: '2026-01-01' } })
    await userEvent.click(screen.getByRole('button', { name: 'Enter the plan' }))
    await screen.findByRole('button', { name: 'Enter the plan' })
    expect(changes(sent)).toEqual([
      {
        method: 'POST',
        path: PLANS,
        csrf: 'the-csrf',
        body: {
          name: 'flat 20',
          instrument_kind: 'index_option',
          per_order_paise: 2000,
          pct: '0.03',
          cap_paise: null,
          effective_from: '2026-01-01',
          note: null,
        },
      },
    ])
  })
  it('verifies a plan that is not verified yet', async () => {
    const sent = serve({
      'GET /api/v1/auth/me': me(),
      [`GET ${PLANS}`]: json({ items: [plan(4, 'flat 20', false), plan(5, 'flat 10', true)] }),
      [`POST ${PLANS}/4/verify`]: json(plan(4, 'flat 20', true)),
    })
    renderWithClient(<AdminCostsPage />)
    expect(await screen.findByText('verified')).toBeInTheDocument()
    await userEvent.click(screen.getByRole('button', { name: 'Verify flat 20' }))
    await screen.findByText('flat 10')
    expect(changes(sent)).toEqual([{ method: 'POST', path: `${PLANS}/4/verify`, csrf: 'the-csrf', body: {} }])
  })
})
