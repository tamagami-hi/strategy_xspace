import { screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it } from 'vitest'
import type { Notice } from '../../../src/api/types/sharing'
import { renderAt } from '../../support/routed'
import { type Route, changes, json } from '../admin/serve'
import { STRATEGIES_PATH, page } from '../runs/fixtures'

const NOTICES = 'GET /api/v1/notifications?limit=20'
const AT = Date.UTC(2026, 9, 30, 10, 10)

function notice(id: string, kind: string, patch: Partial<Notice> = {}): Notice {
  return {
    id,
    kind,
    actor: { id: 'u2', username: 'bob' },
    owner: { username: 'bob' },
    receiver: { username: 'ann' },
    subject: { kind: 'run', id: 'r1', name: 'October' },
    created_ts: AT,
    read_ts: null,
    ...patch,
  }
}

const SHARED = notice('n1', 'run_shared')
const COPIED = notice('n2', 'strategy_copied', { subject: { kind: 'strategy', id: 's2', name: 'straddle' } })
const STOPPED = notice('n3', 'share_stopped', { actor: { id: 'u9', username: 'admin' }, read_ts: AT })
const MINE_STOPPED = notice('n4', 'share_stopped', {
  actor: { id: 'u9', username: 'admin' },
  owner: { username: 'ann' },
  receiver: { username: 'grace' },
  subject: { kind: 'run', id: 'r7', name: 'Mine' },
})

function signedInWith(unread: number): Route {
  return () =>
    Response.json({
      user: { id: 'u1', username: 'ann', role: 'user', must_change_password: false },
      csrf_token: 'the-csrf',
      access_email: 'ann@example.com',
      session_expires_ts: 0,
      reminders: [],
      unread_notifications: unread,
    })
}

function noticesRead(sent: { method: string; path: string }[]) {
  return sent.filter((each) => each.method === 'GET' && each.path.startsWith('/api/v1/notifications')).length
}

function renderBell(items: Notice[], unread: number, extra = {}) {
  return renderAt('/strategies', {
    'GET /api/v1/auth/me': signedInWith(unread),
    [STRATEGIES_PATH]: json(page([])),
    [NOTICES]: json({ items, next_cursor: null, total: items.length, unread_count: unread }),
    ...extra,
  })
}

async function opened(name: string) {
  await userEvent.click(await screen.findByRole('button', { name }))
  return within(await screen.findByRole('menu', { name: 'Notifications' }))
}

describe('the notification bell', () => {
  it('shows the unread count the session read, and reads the list only when it is opened', async () => {
    const { sent } = renderBell([SHARED, COPIED, STOPPED, MINE_STOPPED], 3)
    const bell = await screen.findByRole('button', { name: 'Notifications: 3 unread' })
    expect(bell).toHaveTextContent('3')
    await screen.findByRole('heading', { level: 1, name: 'Strategies' })
    expect(noticesRead(sent)).toBe(0)
    const list = await opened('Notifications: 3 unread')
    await list.findByRole('menuitem', { name: 'bob shared the run October with you' })
    expect(noticesRead(sent)).toBe(1)
    expect(list.getAllByRole('menuitem').map((item) => item.querySelector('span')?.textContent)).toEqual([
      'bob shared the run October with you',
      'bob gave you a copy of straddle',
      "admin stopped sharing bob's run October with you",
      'admin stopped sharing your run Mine with grace',
      'Mark all read',
    ])
    expect(list.getByRole('menuitem', { name: 'bob shared the run October with you' })).toHaveAccessibleDescription(
      '2026-10-30 15:40, unread',
    )
    expect(
      list.getByRole('menuitem', { name: "admin stopped sharing bob's run October with you" }),
    ).toHaveAccessibleDescription('2026-10-30 15:40')
  })

  it('marks a notice read when it is opened and lands on the run it names', async () => {
    const { sent, router } = renderBell([SHARED, COPIED], 2, {
      'POST /api/v1/notifications/n1/read': () => new Response(null, { status: 204 }),
    })
    const list = await opened('Notifications: 2 unread')
    await userEvent.click(await list.findByRole('menuitem', { name: 'bob shared the run October with you' }))
    await waitFor(() => expect(router.state.location.pathname).toBe('/runs/r1'))
    await waitFor(() => expect(changes(sent)).toHaveLength(1))
    expect(changes(sent)[0]).toEqual({
      method: 'POST',
      path: '/api/v1/notifications/n1/read',
      csrf: 'the-csrf',
      body: undefined,
    })
  })

  it('lands on the copy a notice names, and on your run when its share was stopped', async () => {
    const first = renderBell([COPIED, MINE_STOPPED], 2, {
      'POST /api/v1/notifications/n2/read': () => new Response(null, { status: 204 }),
      'POST /api/v1/notifications/n4/read': () => new Response(null, { status: 204 }),
    })
    let list = await opened('Notifications: 2 unread')
    await userEvent.click(await list.findByRole('menuitem', { name: 'bob gave you a copy of straddle' }))
    await waitFor(() => expect(first.router.state.location.pathname).toBe('/strategies/s2'))
    list = await opened('Notifications: 2 unread')
    await userEvent.click(await list.findByRole('menuitem', { name: 'admin stopped sharing your run Mine with grace' }))
    await waitFor(() => expect(first.router.state.location.pathname).toBe('/runs/r7'))
  })

  it('opens a read notice without marking it again, and a stopped share stays where it is', async () => {
    const { sent, router } = renderBell([STOPPED], 0)
    const list = await opened('Notifications')
    await userEvent.click(await list.findByRole('menuitem', { name: "admin stopped sharing bob's run October with you" }))
    await new Promise((settled) => setTimeout(settled, 50))
    expect(changes(sent)).toEqual([])
    expect(router.state.location.pathname).toBe('/strategies')
  })

  it('marks every notice read at once', async () => {
    const { sent } = renderBell([SHARED, COPIED], 2, {
      'POST /api/v1/notifications/read_all': () => new Response(null, { status: 204 }),
    })
    const list = await opened('Notifications: 2 unread')
    await list.findByRole('menuitem', { name: 'bob shared the run October with you' })
    await userEvent.click(list.getByRole('menuitem', { name: 'Mark all read' }))
    await waitFor(() => expect(changes(sent).map((change) => change.path)).toEqual(['/api/v1/notifications/read_all']))
  })

  it('shows no count with nothing unread, and says when there is nothing to show', async () => {
    renderBell([], 0)
    const bell = await screen.findByRole('button', { name: 'Notifications' })
    expect(bell).not.toHaveTextContent(/\d/)
    const list = await opened('Notifications')
    expect(await list.findByRole('menuitem', { name: 'Nothing is shared with you yet' })).toHaveAttribute('aria-disabled', 'true')
    expect(list.getByRole('menuitem', { name: 'Mark all read' })).toHaveAttribute('aria-disabled', 'true')
  })

  it('says when the list cannot be read, keeping the count the session read', async () => {
    renderBell([], 2, {
      [NOTICES]: json({ error: { code: 'internal', message: 'the database is unavailable' } }, 500),
    })
    const list = await opened('Notifications: 2 unread')
    expect(
      await list.findByRole('menuitem', { name: 'The notifications cannot be read: the database is unavailable' }),
    ).toHaveAttribute('aria-disabled', 'true')
    expect(screen.getByRole('button', { name: 'Notifications: 2 unread' })).toBeInTheDocument()
  })
})
