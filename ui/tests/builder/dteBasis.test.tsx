import { fireEvent, screen, waitFor } from '@testing-library/react'
import { describe, expect, it } from 'vitest'
import { straddle, toDocument } from '../../src/builder/draft'
import { readDocument } from '../../src/builder/fromDocument'
import { json } from '../pages/admin/serve'
import { renderAt } from '../support/routed'
import { CATALOGUE } from './catalogue'

describe('which DTE a strategy counts (SPEC-27)', () => {
  it('writes no key for calendar days, so a document stays as it was', () => {
    expect(toDocument(straddle())).not.toHaveProperty('dte_basis')
    expect(toDocument({ ...straddle(), dteBasis: 'session' })).toHaveProperty('dte_basis', 'session')
  })

  it('reads a stored basis back, a written calendar basis as the default', () => {
    const stored = toDocument(straddle())
    expect(readDocument({ ...stored, dte_basis: 'session' })).toMatchObject({ draft: { dteBasis: 'session' }, unread: [] })
    expect(readDocument({ ...stored, dte_basis: 'calendar' })).toMatchObject({ draft: { dteBasis: 'calendar' }, unread: [] })
    expect(readDocument(stored).draft.dteBasis).toBe('calendar')
  })
})

describe('the DTE basis on the builder', () => {
  const open = async () => {
    renderAt('/strategies/new', { 'GET /api/v1/market/underlyings': json(CATALOGUE) })
    return screen.findByLabelText('DTE counts')
  }
  const preview = () => JSON.parse(screen.getByLabelText('The document as JSON').textContent ?? '{}')

  it('offers calendar days and trading sessions and writes the choice', async () => {
    const select = await open()
    expect([...select.querySelectorAll('option')].map((option) => option.textContent)).toEqual(['calendar days', 'trading sessions'])
    fireEvent.change(select, { target: { value: 'session' } })
    await waitFor(() => expect(preview().dte_basis).toBe('session'))
  })

  it('says what a trading session counts', async () => {
    await open()
    expect(
      screen.getByText("The filter and an expression's dte read it. Trading sessions count the holiday table's sessions to the expiry."),
    ).toBeInTheDocument()
  })
})
