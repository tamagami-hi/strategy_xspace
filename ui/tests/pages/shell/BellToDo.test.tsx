import { fireEvent, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import type { Reminder } from '../../../src/api/types'
import type { ToDo } from '../../../src/api/types/toDo'
import { renderAt } from '../../support/routed'
import { type Route, changes, confirmChange, json } from '../admin/serve'

const ME = 'GET /api/v1/auth/me'
const NOTICES = 'GET /api/v1/notifications?limit=20'
const SPLITS = '/api/v1/admin/stock-splits'
const NOW = Date.UTC(2026, 11, 25, 6, 0)
const DAY_MS = 86_400_000
const FAILED_TS = 1_793_449_800_000

const SPLIT: ToDo = {
  kind: 'split_to_confirm',
  split: { id: 7, symbol: 'TECHM', first_day: '2026-11-30', new_shares: 2, old_shares: 1, kind: null, event: null },
}
const none = (exchange: string) => ({ exchange, held: 0, year_before: 15 })
const EVERYTHING: ToDo[] = [
  SPLIT,
  { kind: 'split_to_confirm', split: { id: 8, symbol: 'WIPRO', first_day: '2026-12-02', new_shares: 2, old_shares: 1, kind: 'bonus' } },
  {
    kind: 'split_to_confirm',
    split: { id: 9, symbol: 'LT', first_day: '2026-12-22', new_shares: 1361, old_shares: 1250, kind: 'split', event: 'rights' },
  },
  {
    kind: 'split_to_confirm',
    split: { id: 10, symbol: 'VEDL', first_day: '2026-04-30', new_shares: 13_317, old_shares: 5_000, kind: 'split', event: 'demerger' },
  },
  { kind: 'lot_rises', day: '2026-11-27', symbols: ['GMRAIRPORT', 'TECHM'] },
  { kind: 'holidays_missing', year: 2027, exchanges: [none('NSE'), none('BSE')] },
  { kind: 'rate_change_undated', rate_ppb: 55_000_000, last_week_before: '2026-10-02', first_week_at_rate: '2026-10-09' },
  { kind: 'charges_to_check', from: '2027-04-01', to: '2027-05-16', exchanges: ['NSE', 'BSE'] },
]
const REMINDERS: Reminder[] = [
  { kind: 'risk_free_rate_stale', last_entered_ts: NOW - 9 * DAY_MS, last_fetched_ts: null, in_force: { id: 7, effective_from: '2026-12-04', rate_ppb: 60_000_000 } },
  { kind: 'lot_refresh_failed', failed_ts: FAILED_TS, error: 'the broker answered 503' },
  { kind: 'rate_import_failed', failed_ts: FAILED_TS, error: null },
]
const TOLD = [
  ['Confirm the 2-for-1 split or bonus of TECHM, first day 2026-11-30', 'Opens Splits, bonuses and rights', '/admin/costs/splits', 'split-7'],
  ['Confirm the 1:1 bonus of WIPRO, first day 2026-12-02', 'Opens Splits, bonuses and rights', '/admin/costs/splits', 'split-8'],
  ['Confirm the rights issue of LT, first day 2026-12-22', 'Opens Splits, bonuses and rights', '/admin/costs/splits', 'split-9'],
  ['Confirm the demerger of VEDL, first day 2026-04-30', 'Opens Splits, bonuses and rights', '/admin/costs/splits', 'split-10'],
  [
    "The lots of GMRAIRPORT and TECHM rose in NSE's file of 2026-11-27, and no row explains it. It may be a rights issue, a split or bonus, or NSE's own revision: look at the exchange's notice",
    'Opens Splits, bonuses and rights',
    '/admin/costs/splits',
    'rises-2026-11-27',
  ],
  ['Enter the exchange holidays of 2027: NSE and BSE have none yet', 'Opens Holidays', '/admin/holidays', ''],
  [
    "Enter the repo rate change to 5.5%: RBI moved it between 2026-10-02 and 2026-10-09, and its figures do not give the day",
    'Opens Repo rate',
    '/admin/rates',
    '',
  ],
  [
    'Look at the charges of NSE and BSE: they usually change on 1 April and 1 October, and no row from 2027-04-01 to 2027-05-16 is entered yet',
    'Opens Charges',
    '/admin/costs/charges',
    '',
  ],
  ["Check RBI's repo rate and enter it again, changed or not: 6.00% is in force since 2026-12-04, last entered 9 days ago", 'Opens Repo rate', '/admin/rates', ''],
  ['The lot refresh failed at 2026-10-31 18:00: the broker answered 503. No lot size changed.', 'Opens Lots by day', '/admin/lot-days', ''],
  ['The rate import failed at 2026-10-31 18:00. No rate was entered.', 'Opens Repo rate', '/admin/rates', ''],
] as const
const SHARED = {
  id: 'n1',
  kind: 'run_shared',
  actor: { id: 'u2', username: 'bob' },
  owner: { username: 'bob' },
  receiver: { username: 'admin' },
  subject: { kind: 'run', id: 'r1', name: 'October' },
  created_ts: FAILED_TS,
  read_ts: null,
}

function meWith(role: 'admin' | 'user', toDo: () => ToDo[], reminders: Reminder[] = []): Route {
  return () =>
    Response.json({
      user: { id: 'u1', username: 'admin', role, must_change_password: false },
      csrf_token: 'the-csrf',
      access_email: 'admin@example.com',
      session_expires_ts: 0,
      reminders,
      to_do: toDo(),
      unread_notifications: 1,
    })
}

function renderBell(me: Route, routes = {}, path = '/strategies') {
  return renderAt(path, {
    [ME]: me,
    [NOTICES]: json({ items: [SHARED], next_cursor: null, total: 1, unread_count: 1 }),
    ...routes,
  })
}

async function opened(name: string) {
  await userEvent.click(await screen.findByRole('button', { name }))
  return within(await screen.findByRole('menu', { name: 'Notifications' }))
}

describe('what the admin has to do, in the bell', () => {
  beforeEach(() => {
    vi.spyOn(Date, 'now').mockReturnValue(NOW)
  })
  afterEach(() => {
    vi.restoreAllMocks()
  })

  it('stands above the share notices, each in one line with the page it opens, and is counted', async () => {
    renderBell(meWith('admin', () => EVERYTHING, REMINDERS))
    const list = await opened('Notifications: 11 to do, 1 unread')
    expect(screen.getByRole('button', { name: 'Notifications: 11 to do, 1 unread' })).toHaveTextContent('12')
    await list.findByRole('menuitem', { name: 'bob shared the run October with you' })
    const shown = list.getAllByRole('menuitem').map((item) => item.querySelector('span')?.textContent)
    expect(shown).toEqual([...TOLD.map(([text]) => text), 'bob shared the run October with you', 'Mark all read'])
    for (const [text, opens] of TOLD) {
      expect(list.getByRole('menuitem', { name: text })).toHaveAccessibleDescription(opens)
    }
  })

  it.each(TOLD)('%s leads to its page and its row', async (text, _, path, row) => {
    const { router } = renderBell(meWith('admin', () => EVERYTHING, REMINDERS))
    const list = await opened('Notifications: 11 to do, 1 unread')
    await userEvent.click(list.getByRole('menuitem', { name: text }))
    await waitFor(() => expect(router.state.location.pathname).toBe(path))
    expect(router.state.location.hash).toBe(row)
  })

  it.each([
    [['TECHM'], 'The lot of TECHM rose'],
    [['DLF', 'ITC', 'LT'], 'The lots of DLF, ITC and LT rose'],
    [['DLF', 'ITC', 'LT', 'SBIN'], 'The lots of DLF, ITC, LT and 1 more rose'],
    [['DLF', 'ITC', 'LT', 'SBIN', 'TCS', 'WIPRO'], 'The lots of DLF, ITC, LT and 3 more rose'],
  ])('names the stocks of a day, the first three of many: %j', async (symbols, words) => {
    renderBell(meWith('admin', () => [{ kind: 'lot_rises', day: '2026-11-27', symbols }]))
    const list = await opened('Notifications: 1 to do, 1 unread')
    const said = new RegExp(`^${words} in NSE's file of 2026-11-27, and no row explains it\\.`)
    expect(list.getByRole('menuitem', { name: said })).toHaveAccessibleDescription('Opens Splits, bonuses and rights')
  })

  it('still tells the reminders where the API says nothing of what is to do', async () => {
    const before = () =>
      Response.json({
        user: { id: 'u1', username: 'admin', role: 'admin', must_change_password: false },
        csrf_token: 'the-csrf',
        access_email: 'admin@example.com',
        session_expires_ts: 0,
        reminders: REMINDERS,
        unread_notifications: 0,
      })
    renderBell(before, { [NOTICES]: json({ items: [], next_cursor: null, total: 0, unread_count: 0 }) })
    const list = await opened('Notifications: 3 to do')
    expect(list.getAllByRole('menuitem').map((item) => item.querySelector('span')?.textContent)).toEqual([
      ...TOLD.slice(-3).map(([text]) => text),
      'Nothing is shared with you yet',
      'Mark all read',
    ])
  })

  it.each([
    [[none('BSE')], 'BSE has none yet'],
    [[{ exchange: 'NSE', held: 1, year_before: 15 }], 'NSE has 1, against 15 in 2026'],
    [[{ exchange: 'NSE', held: 1, year_before: 15 }, none('BSE')], 'NSE has 1, against 15 in 2026; BSE has none yet'],
  ])('says how many holidays a year holds beside the one before: %j', async (exchanges, words) => {
    renderBell(meWith('admin', () => [{ kind: 'holidays_missing', year: 2027, exchanges }]))
    const list = await opened('Notifications: 1 to do, 1 unread')
    expect(list.getByRole('menuitem', { name: `Enter the exchange holidays of 2027: ${words}` })).toBeInTheDocument()
  })

  it('passes over a kind it does not know', async () => {
    const later = { kind: 'something_later' } as unknown as ToDo
    renderBell(meWith('admin', () => [later, SPLIT]))
    const list = await opened('Notifications: 1 to do, 1 unread')
    expect(list.getByRole('menuitem', { name: TOLD[0][0] })).toBeInTheDocument()
  })

  it('tells a plain user nothing of it', async () => {
    renderBell(meWith('user', () => EVERYTHING, REMINDERS))
    const list = await opened('Notifications: 1 unread')
    await list.findByRole('menuitem', { name: 'bob shared the run October with you' })
    expect(list.getAllByRole('menuitem')).toHaveLength(2)
  })

  it('reads what is to do again when the bell is opened', async () => {
    let waiting: ToDo[] = []
    renderBell(meWith('admin', () => waiting))
    await screen.findByRole('button', { name: 'Notifications: 1 unread' })
    waiting = [SPLIT]
    const list = await opened('Notifications: 1 unread')
    expect(await list.findByRole('menuitem', { name: TOLD[0][0] })).toBeInTheDocument()
  })
})

const ROW = {
  ...(SPLIT.kind === 'split_to_confirm' && SPLIT.split),
  source: 'nse',
  note: '',
  entered_by: null,
  entered_ts: 0,
  confirmed_by: null,
  confirmed_ts: null,
}

const CHARGE = {
  id: 2,
  exchange: 'NSE',
  instrument_kind: 'index_option',
  component: 'stt',
  side: 'sell',
  basis: 'premium_turnover',
  rate_pct: '0.15',
  applies_to: null,
  effective_from: '2026-04-01',
  source: 'the budget',
  verified: true,
  verified_ts: null,
  note: '',
}
const RATE = {
  id: 7,
  effective_from: '2026-10-07',
  rate_ppb: 52_500_000,
  rate_pct: '5.25',
  source: 'admin',
  entered_by: { username: 'admin' },
  entered_ts: 0,
  note: null,
  verified: null,
  evidence: null,
}

describe('what was to do and is done', () => {
  it('leaves the bell once the split is removed', async () => {
    let waiting: ToDo[] = [SPLIT]
    renderBell(
      meWith('admin', () => waiting),
      {
        [`GET ${SPLITS}`]: json({ items: [ROW] }),
        [`DELETE ${SPLITS}/7`]: () => {
          waiting = []
          return new Response(null, { status: 204 })
        },
      },
      '/admin/costs/splits',
    )
    await screen.findByRole('button', { name: 'Notifications: 1 to do, 1 unread' })
    await userEvent.click(await screen.findByRole('button', { name: 'Remove TECHM 2026-11-30' }))
    await confirmChange('Remove the 2-for-1 split or bonus of TECHM')
    expect(await screen.findByRole('button', { name: 'Notifications: 1 unread' })).toBeInTheDocument()
  })

  it('leaves the bell once the rise is put away', async () => {
    let waiting: ToDo[] = [{ kind: 'lot_rises', day: '2026-11-27', symbols: ['TECHM'] }]
    const rise = { symbol: 'TECHM', day: '2026-11-27', first_day: '2026-11-30', was: 600, lot: 640 }
    renderBell(
      meWith('admin', () => waiting),
      {
        [`GET ${SPLITS}`]: json({ items: [] }),
        'GET /api/v1/admin/lot-rises': json({ looked: true, items: [rise] }),
        'POST /api/v1/admin/lot-rises/put-away': () => {
          waiting = []
          return new Response(null, { status: 204 })
        },
      },
      '/admin/costs/splits',
    )
    await screen.findByRole('button', { name: 'Notifications: 1 to do, 1 unread' })
    await userEvent.click(await screen.findByRole('button', { name: 'Not a split, rights issue or demerger: TECHM 2026-11-27' }))
    await confirmChange("Put away the rise of TECHM's lot")
    expect(await screen.findByRole('button', { name: 'Notifications: 1 unread' })).toBeInTheDocument()
  })

  it('leaves the bell once the holidays are entered', async () => {
    let waiting: ToDo[] = [{ kind: 'holidays_missing', year: 2027, exchanges: [none('NSE')] }]
    const day = { id: 1, date: '2027-01-26', exchange: 'NSE', description: 'Republic Day', source: 'NSE' }
    const { sent } = renderBell(
      meWith('admin', () => waiting),
      {
        'GET /api/v1/admin/holidays': json({ items: [] }),
        'GET /api/v1/admin/weekend-sessions': json({ items: [] }),
        'POST /api/v1/admin/holidays': () => {
          waiting = []
          return Response.json(day, { status: 201 })
        },
      },
      '/admin/holidays',
    )
    await screen.findByRole('button', { name: 'Notifications: 1 to do, 1 unread' })
    const form = within(await screen.findByRole('form', { name: 'Enter a holiday' }))
    fireEvent.change(form.getByLabelText('Date'), { target: { value: day.date } })
    await userEvent.type(form.getByLabelText('Description'), day.description)
    await userEvent.type(form.getByLabelText('Source'), day.source)
    await userEvent.click(form.getByRole('button', { name: 'Enter the holiday' }))
    await confirmChange('Enter the NSE holiday on 2027-01-26, Republic Day')
    await waitFor(() => expect(changes(sent)).toHaveLength(1))
    expect(await screen.findByRole('button', { name: 'Notifications: 1 unread' })).toBeInTheDocument()
  })

  it('leaves the bell once a charge row is changed to the day they change', async () => {
    let waiting: ToDo[] = [{ kind: 'charges_to_check', from: '2027-04-01', to: '2027-05-16', exchanges: ['NSE', 'BSE'] }]
    renderBell(
      meWith('admin', () => waiting),
      {
        'GET /api/v1/admin/charges': json({ items: [CHARGE] }),
        'PATCH /api/v1/admin/charges/2': () => {
          waiting = []
          return Response.json({ ...CHARGE, effective_from: '2027-04-01' })
        },
      },
      '/admin/costs/charges',
    )
    await screen.findByRole('button', { name: 'Notifications: 1 to do, 1 unread' })
    await userEvent.click(await screen.findByRole('button', { name: 'Change NSE index_option stt on sell from 2026-04-01' }))
    fireEvent.change(screen.getByLabelText('From'), { target: { value: '2027-04-01' } })
    await userEvent.click(screen.getByRole('button', { name: 'Change the row' }))
    await confirmChange('NSE index_option stt on sell at 0.15% from 2027-04-01')
    expect(await screen.findByRole('button', { name: 'Notifications: 1 unread' })).toBeInTheDocument()
  })

  it('leaves the bell once a rate is corrected to the one RBI moved to', async () => {
    let waiting: ToDo[] = [
      { kind: 'rate_change_undated', rate_ppb: 55_000_000, last_week_before: '2026-10-02', first_week_at_rate: '2026-10-09' },
    ]
    renderBell(
      meWith('admin', () => waiting),
      {
        'GET /api/v1/admin/risk-free-rates': json({ items: [RATE] }),
        'PATCH /api/v1/admin/risk-free-rates/7': () => {
          waiting = []
          return Response.json({ ...RATE, rate_pct: '5.50' })
        },
      },
      '/admin/rates',
    )
    await screen.findByRole('button', { name: 'Notifications: 1 to do, 1 unread' })
    await userEvent.type(await screen.findByLabelText('Corrected rate, %'), '5.50')
    await userEvent.type(screen.getByLabelText('Why'), 'the release')
    await userEvent.click(screen.getByRole('button', { name: 'Correct the rate' }))
    await confirmChange('Correct the rate from 2026-10-07 to 5.50%: the release')
    expect(await screen.findByRole('button', { name: 'Notifications: 1 unread' })).toBeInTheDocument()
  })
})
