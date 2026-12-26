import { screen, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import type { RateImportState } from '../../../src/api/types/admin'
import { AdminRatesPage } from '../../../src/pages/admin/AdminRatesPage'
import { check, importState } from './rateFixture'
import { confirmChange, json, me, renderWithClient, serve } from './serve'

const RATES = '/api/v1/admin/risk-free-rates'
const IMPORT = '/api/v1/admin/rates/import'
const UNREAD = check({ answer: 'not_checked', week: null })

function page(first: RateImportState) {
  const shown = { state: first }
  const refused = { error: { code: 'conflict', message: 'a rate import is already waiting or running' } }
  const sent = serve({
    'GET /api/v1/auth/me': me(),
    [`GET ${RATES}`]: json({ items: [] }),
    [`GET ${IMPORT}`]: () => Response.json(shown.state),
    [`POST ${IMPORT}`]: json(refused, 409),
  })
  renderWithClient(<AdminRatesPage />)
  return { shown, sent }
}

describe('an import the page did not ask for', () => {
  beforeEach(() => {
    vi.useFakeTimers({ shouldAdvanceTime: true })
  })
  afterEach(() => {
    vi.useRealTimers()
  })

  it('is followed to its end, and the rows are read again with it', async () => {
    const { shown, sent } = page(importState({ waiting: true, last: null, check: UNREAD }))
    const line = await screen.findByRole('region', { name: "RBI's figures" })
    expect(within(line).getByText('An import is waiting')).toBeInTheDocument()
    shown.state = importState()
    await vi.advanceTimersByTimeAsync(6_000)
    expect(await within(line).findByText(/Last read/)).toBeInTheDocument()
    expect(within(line).getByRole('button', { name: 'Import now' })).toBeEnabled()
    expect(screen.getByRole('region', { name: 'The rate in force' })).toHaveTextContent('Checked:')
    expect(sent.filter((each) => each.path === RATES)).toHaveLength(2)
    const reads = sent.length
    await vi.advanceTimersByTimeAsync(20_000)
    expect(sent).toHaveLength(reads)
  })

  it('is shown when it is why another is refused', async () => {
    const { shown } = page(importState())
    const line = await screen.findByRole('region', { name: "RBI's figures" })
    const user = userEvent.setup({ advanceTimers: vi.advanceTimersByTime })
    await user.click(within(line).getByRole('button', { name: 'Import now' }))
    shown.state = importState({ waiting: true })
    await confirmChange("Read RBI's figures")
    expect(await within(line).findByText('An import is waiting')).toBeInTheDocument()
    expect(within(line).getByText(/already waiting or running/)).toBeInTheDocument()
  })
})
