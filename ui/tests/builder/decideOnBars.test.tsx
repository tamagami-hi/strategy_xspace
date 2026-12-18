import { fireEvent, screen, waitFor } from '@testing-library/react'
import { describe, expect, it } from 'vitest'
import { straddle, toDocument } from '../../src/builder/draft'
import { readDocument } from '../../src/builder/fromDocument'
import { json } from '../pages/admin/serve'
import { renderAt } from '../support/routed'
import { CATALOGUE } from './catalogue'

describe('deciding entries on bars (SPEC-42)', () => {
  it('writes no key for None, so a document stays as it was, and the timeframe under timing', () => {
    expect(toDocument(straddle()).timing).not.toHaveProperty('decide_on_bars')
    expect(toDocument({ ...straddle(), decideOnBars: '5m' }).timing).toHaveProperty('decide_on_bars', '5m')
  })

  it('reads each timeframe back through a save and a load, and null or an absent key as None', () => {
    for (const bars of ['1m', '3m', '5m', '10m', '15m', '30m', '60m'] as const) {
      const saved = toDocument({ ...straddle(), decideOnBars: bars })
      expect(readDocument(saved)).toMatchObject({ draft: { decideOnBars: bars }, unread: [] })
    }
    const stored = toDocument(straddle())
    expect(readDocument(stored)).toMatchObject({ draft: { decideOnBars: 'none' }, unread: [] })
    const withNull = { ...stored, timing: { ...stored.timing, decide_on_bars: null } }
    expect(readDocument(withNull)).toMatchObject({ draft: { decideOnBars: 'none' }, unread: [] })
  })
})

describe('the decide-on-bars control on the builder', () => {
  const open = async () => {
    renderAt('/strategies/new', { 'GET /api/v1/market/underlyings': json(CATALOGUE) })
    return screen.findByLabelText('Decide entries on bars')
  }
  const preview = () => JSON.parse(screen.getByLabelText('The document as JSON').textContent ?? '{}')

  it('offers None and each minute timeframe, None first, and writes the choice', async () => {
    const select = await open()
    expect([...select.querySelectorAll('option')].map((option) => option.getAttribute('value'))).toEqual([
      'none',
      '1m',
      '3m',
      '5m',
      '10m',
      '15m',
      '30m',
      '60m',
    ])
    expect(select).toHaveValue('none')
    expect(preview().timing).not.toHaveProperty('decide_on_bars')
    fireEvent.change(select, { target: { value: '3m' } })
    await waitFor(() => expect(preview().timing.decide_on_bars).toBe('3m'))
    fireEvent.change(select, { target: { value: 'none' } })
    await waitFor(() => expect(preview().timing).not.toHaveProperty('decide_on_bars'))
  })

  it('says what deciding on bars changes', async () => {
    await open()
    expect(screen.getByText("Every entry waits for a bar's close and reads its close prices.")).toBeInTheDocument()
  })
})
