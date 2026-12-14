import { fireEvent, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it } from 'vitest'
import { straddle, toDocument } from '../../src/builder/draft'
import { fromDocument } from '../../src/builder/fromDocument'
import { json } from '../pages/admin/serve'
import { renderAt } from '../support/routed'
import { CATALOGUE } from './catalogue'

describe('the seconds after which an entry with an unfilled leg is cancelled', () => {
  it('writes no key while it is empty, so the document stays as it was', () => {
    expect(toDocument(straddle())).not.toHaveProperty('unfilled_entry_cancel_seconds')
    expect(toDocument({ ...straddle(), unfilledCancel: '30' })).toHaveProperty('unfilled_entry_cancel_seconds', 30)
  })

  it('reads it back from a stored document, and empty when it is absent', () => {
    expect(fromDocument(toDocument({ ...straddle(), unfilledCancel: '45' })).unfilledCancel).toBe('45')
    expect(fromDocument(toDocument(straddle())).unfilledCancel).toBe('')
  })

  it('is offered beside the choice for a leg that cannot be resolved, and written into the document', async () => {
    renderAt('/strategies/new', { 'GET /api/v1/market/underlyings': json(CATALOGUE) })
    const execution = within(await screen.findByRole('group', { name: 'Execution' }))
    await userEvent.click(execution.getByRole('button', { name: /^More options/ }))
    const field = execution.getByLabelText('Cancel the entry when a leg has not filled after, seconds (optional)')
    fireEvent.change(field, { target: { value: '30' } })
    const preview = () => JSON.parse(screen.getByLabelText('The document as JSON').textContent ?? '{}')
    await waitFor(() => expect(preview().unfilled_entry_cancel_seconds).toBe(30))
  })
})
