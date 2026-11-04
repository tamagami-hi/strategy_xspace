import { fireEvent, screen, waitFor } from '@testing-library/react'
import { describe, expect, it } from 'vitest'
import { straddle, toDocument } from '../../src/builder/draft'
import { fractionOfPercent, percentOfFraction } from '../../src/builder/values'
import { json } from '../pages/admin/serve'
import { renderAt } from '../support/routed'
import { CATALOGUE } from './catalogue'

describe('the ruin level, typed as a percentage and stored as a fraction (ANA-8)', () => {
  it.each([
    ['25', 0.25],
    ['12.5', 0.125],
    ['12.3', 0.123],
    ['0.1', 0.001],
    ['100', 1],
  ])('stores %s%% exactly, with no float noise', (typed, stored) => {
    expect(fractionOfPercent(typed)).toBe(stored)
  })

  it.each([
    [0.25, '25'],
    [0.125, '12.5'],
    [0.123, '12.3'],
    [0.001, '0.1'],
    [1, '100'],
  ])('shows %s as %s%%', (stored, shown) => {
    expect(percentOfFraction(stored)).toBe(shown)
  })

  it('leaves what is no number for the server to refuse, and empty as nothing', () => {
    expect(fractionOfPercent('lots')).toBe('lots')
    expect(fractionOfPercent('  ')).toBeNull()
    expect(percentOfFraction(null)).toBe('')
    expect(percentOfFraction(undefined)).toBe('')
  })

  it('writes no key at all while it is empty, so the document stays as it was', () => {
    expect(toDocument(straddle())).not.toHaveProperty('ruin_level')
    expect(toDocument({ ...straddle(), ruinLevel: '25' })).toHaveProperty('ruin_level', 0.25)
  })
})

describe('the ruin level on the builder', () => {
  const open = async () => {
    renderAt('/strategies/new', { 'GET /api/v1/market/underlyings': json(CATALOGUE) })
    return screen.findByLabelText('Ruin level, % of capital lost')
  }
  const preview = () => JSON.parse(screen.getByLabelText('The document as JSON').textContent ?? '{}')

  it('says what empty means and that it changes no trade', async () => {
    await open()
    expect(screen.getByText('Empty means equity reaching zero. Measured after the run; it changes no trade.')).toBeInTheDocument()
  })

  it('writes the fraction into the document', async () => {
    fireEvent.change(await open(), { target: { value: '25' } })
    await waitFor(() => expect(preview().ruin_level).toBe(0.25))
  })

  it.each(['0', '150'])('asks again for %s, which no ruin level can be', async (typed) => {
    fireEvent.change(await open(), { target: { value: typed } })
    expect(await screen.findByText('Type a percentage above 0, at most 100.')).toBeInTheDocument()
  })
})
