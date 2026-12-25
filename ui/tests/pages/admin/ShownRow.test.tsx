import { screen, waitFor, within } from '@testing-library/react'
import { describe, expect, it } from 'vitest'
import { renderAt, signedIn } from '../../support/routed'
import { json } from './serve'

const SPLITS = 'GET /api/v1/admin/stock-splits'
const RISES = 'GET /api/v1/admin/lot-rises'
const LT = {
  id: 9,
  symbol: 'LT',
  first_day: '2026-12-22',
  new_shares: 1361,
  old_shares: 1250,
  kind: 'split',
  event: 'rights',
  source: 'NSE circular',
  note: '',
  entered_by: { username: 'admin' },
  entered_ts: 0,
  confirmed_by: null,
  confirmed_ts: null,
}
const VEDL = { ...LT, id: 10, symbol: 'VEDL', first_day: '2026-04-30', event: 'demerger' }
const rise = (symbol: string, day: string) => ({ symbol, day, first_day: null, was: 600, lot: 640 })

function opened(hash: string) {
  return renderAt(`/admin/costs/splits${hash}`, {
    'GET /api/v1/auth/me': signedIn('admin'),
    [SPLITS]: json({ items: [LT, VEDL] }),
    [RISES]: json({ looked: true, items: [rise('DLF', '2026-11-27'), rise('SBIN', '2026-12-21'), rise('TECHM', '2026-12-21')] }),
  })
}

describe('the row a notification opens', () => {
  it.each([
    ['#split-9', 'Confirm LT 2026-12-22 as a rights issue'],
    ['#split-10', 'Confirm VEDL 2026-04-30 as a demerger'],
    ['#rises-2026-12-21', 'Enter a row for SBIN 2026-12-21'],
  ])('at %s is ready at %s once the rows are read', async (hash, name) => {
    opened(hash)
    const button = await screen.findByRole('button', { name })
    await waitFor(() => expect(button).toHaveFocus())
    expect(button.closest('tr')).toHaveAttribute('aria-current', 'true')
    expect(within(screen.getByRole('main')).getAllByRole('row', { current: true })).toHaveLength(1)
  })

  it.each(['', '#split-77'])('takes no focus where no row is asked for or it is gone: "%s"', async (hash) => {
    opened(hash)
    await screen.findByRole('button', { name: 'Confirm LT 2026-12-22 as a rights issue' })
    await screen.findByRole('button', { name: 'Enter a row for DLF 2026-11-27' })
    expect(document.activeElement).toBe(document.body)
    expect(screen.queryAllByRole('row', { current: true })).toHaveLength(0)
  })
})
