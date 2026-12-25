import { screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it } from 'vitest'
import { stockSplitsKey } from '../../../src/api/queries/admin'
import { appQueryClient } from '../../../src/api/queryClient'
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
const rise = (symbol: string, day: string) => ({ symbol, day, first_day: null, earliest: null, was: 600, lot: 640 })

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

const MINUTE_MS = 60_000
const CONFIRM_LT = 'Confirm LT 2026-12-22 as a rights issue'

function withBell(path: string, items: () => object[], client = appQueryClient()) {
  return renderAt(
    path,
    {
      'GET /api/v1/auth/me': () =>
        Response.json({
          user: { id: 'u1', username: 'ann', role: 'admin', must_change_password: false },
          csrf_token: 'the-csrf',
          access_email: 'ann@example.com',
          session_expires_ts: 0,
          reminders: [],
          to_do: [{ kind: 'split_to_confirm', split: LT }],
          unread_notifications: 0,
        }),
      'GET /api/v1/notifications?limit=20': json({ items: [], next_cursor: null, total: 0, unread_count: 0 }),
      'GET /api/v1/admin/holidays': json({ items: [] }),
      'GET /api/v1/admin/weekend-sessions': json({ items: [] }),
      [SPLITS]: () => Response.json({ items: items() }),
      [RISES]: json({ looked: true, items: [] }),
    },
    client,
  )
}

async function chooseTheLine() {
  await userEvent.click(await screen.findByRole('button', { name: /^Notifications/ }))
  await userEvent.click(await screen.findByRole('menuitem', { name: 'Confirm the rights issue of LT, first day 2026-12-22' }))
}

describe('the row a line of the bell opens', () => {
  it('is found though the list was kept from an earlier visit, before the row was there', async () => {
    const client = appQueryClient()
    client.setQueryData(stockSplitsKey, { items: [VEDL] }, { updatedAt: Date.now() - MINUTE_MS })
    withBell('/admin/holidays', () => [LT, VEDL], client)
    await chooseTheLine()
    await waitFor(() => expect(screen.getByRole('button', { name: CONFIRM_LT })).toHaveFocus())
  })

  it('is read and found though the page was open already, before the row was there', async () => {
    let items = [VEDL]
    withBell('/admin/costs/splits', () => items)
    await screen.findByRole('button', { name: 'Confirm VEDL 2026-04-30 as a demerger' })
    items = [LT, VEDL]
    await chooseTheLine()
    await waitFor(() => expect(screen.getByRole('button', { name: CONFIRM_LT })).toHaveFocus())
  })

  it('takes the focus again when its line is chosen again, and never by itself', async () => {
    let items = [LT, VEDL]
    const { client } = withBell('/admin/costs/splits', () => items)
    await chooseTheLine()
    const button = await screen.findByRole('button', { name: CONFIRM_LT })
    await waitFor(() => expect(button).toHaveFocus())
    screen.getByLabelText('Stock').focus()
    items = [LT, { ...VEDL, note: 'changed' }]
    await client.invalidateQueries({ queryKey: stockSplitsKey })
    await screen.findByText('changed')
    expect(screen.getByLabelText('Stock')).toHaveFocus()
    await chooseTheLine()
    await waitFor(() => expect(screen.getByRole('button', { name: CONFIRM_LT })).toHaveFocus())
  })
})
