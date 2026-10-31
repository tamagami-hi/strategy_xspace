import { screen } from '@testing-library/react'
import { describe, expect, it } from 'vitest'
import { json } from '../admin/serve'
import { renderAt } from '../../support/routed'

describe('the strategy list', () => {
  it("lists the user's strategies, each with a link to set up a run of its latest version", async () => {
    renderAt('/strategies', {
      'GET /api/v1/strategies?limit=500': json({
        items: [{ id: 's1', name: 'straddle', latest_version: 2, updated_ts: 0, runs: 3 }],
        next_cursor: null,
        total: 1,
      }),
    })
    const link = await screen.findByRole('link', { name: 'Set up a run of straddle' })
    expect(link).toHaveAttribute('href', '/runs/new?strategy=s1&version=2')
    expect(screen.getByRole('row', { name: /straddle/ })).toHaveTextContent('straddle23')
  })
})
