import { screen } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it } from 'vitest'
import { json } from '../admin/serve'
import { renderAt } from '../../support/routed'

describe('the strategy list', () => {
  it("lists the user's strategies, each with a link to set up a run of its latest version", async () => {
    renderAt('/strategies', {
      'GET /api/v1/strategies?limit=500': json({
        items: [{ id: 's1', name: 'straddle', latest_version: 2, updated_ts: 0, runs: 3, underlyings: ['NIFTY'] }],
        next_cursor: null,
        total: 1,
      }),
    })
    const link = await screen.findByRole('link', { name: 'Set up a run of straddle' })
    expect(link).toHaveAttribute('href', '/runs/new?strategy=s1&version=2')
    expect(screen.getByRole('row', { name: /straddle/ })).toHaveTextContent('straddleNIFTY23')
  })

  it('links to each strategy, and names who a copy came from', async () => {
    renderAt('/strategies', {
      'GET /api/v1/strategies?limit=500': json({
        items: [
          { id: 's1', name: 'straddle', latest_version: 2, updated_ts: 0, runs: 3, underlyings: ['NIFTY', 'SENSEX'], archived: false, copied_from: null },
          {
            id: 's2',
            name: 'given',
            latest_version: 1,
            underlyings: ['NIFTY'],
            updated_ts: 0,
            runs: 0,
            archived: false,
            copied_from: { strategy_id: 's9', version: 4, owner_username: 'ann' },
          },
        ],
        next_cursor: null,
        total: 2,
      }),
    })
    expect(await screen.findByRole('link', { name: 'straddle' })).toHaveAttribute('href', '/strategies/s1')
    expect(screen.getByText('from ann')).toBeInTheDocument()
    expect(screen.getByRole('cell', { name: 'NIFTY, SENSEX' })).toBeInTheDocument()
  })

  it('shows archived strategies on a switch', async () => {
    renderAt('/strategies', {
      'GET /api/v1/strategies?limit=500': json({ items: [], next_cursor: null, total: 0 }),
      'GET /api/v1/strategies?archived=true&limit=500': json({
        items: [{ id: 's3', name: 'old', latest_version: 1, updated_ts: 0, runs: 0, underlyings: ['NIFTY'], archived: true, copied_from: null }],
        next_cursor: null,
        total: 1,
      }),
    })
    await userEvent.click(await screen.findByRole('checkbox', { name: 'Show archived' }))
    expect(await screen.findByRole('link', { name: 'old' })).toBeInTheDocument()
    expect(screen.getByText('archived')).toBeInTheDocument()
  })
})
