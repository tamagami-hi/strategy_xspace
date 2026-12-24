import { screen, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it } from 'vitest'
import { readableDetail } from '../../../src/format/detail'
import { targetText } from '../../../src/pages/admin/AdminAuditPage'
import { renderAt } from '../../support/routed'
import { json } from './serve'

const AUDIT = 'GET /api/v1/admin/audit?limit=100'
const row = (id: number, action: string, fields: object = {}) => ({
  id,
  at_ts: 1_793_449_800_000,
  actor_id: 'u1',
  actor_username: 'admin',
  action,
  target_kind: 'user',
  target_id: 'u2',
  target_name: 'ann',
  access_email: 'admin@example.com',
  address: '10.0.0.5',
  detail: { was: 'a@b.c' },
  ...fields,
})
const page = (items: unknown[], next: string | null = null, total: number | null = items.length) =>
  json({ items, next_cursor: next, total })

describe('AdminAuditPage', () => {
  it('shows who did what to what, from where, with the detail', async () => {
    renderAt('/admin/audit', { [AUDIT]: page([row(9, 'user_disabled')]) })
    const line = (await screen.findByRole('cell', { name: 'user_disabled' })).closest('tr') as HTMLElement
    expect(within(line).getByText('2026-10-31 18:00')).toBeInTheDocument()
    expect(within(line).getByText('admin')).toBeInTheDocument()
    expect(within(line).getByText('user ann')).toBeInTheDocument()
    expect(within(line).getByText('admin@example.com')).toBeInTheDocument()
    expect(within(line).getByText('10.0.0.5')).toBeInTheDocument()
    expect(within(line).getByText('was a@b.c')).toBeInTheDocument()
  })

  it('names a target by the name the log gives, never by its id, and says when it is gone', () => {
    const uuid = '01a204ad-d3fe-764b-9e22-b1191ca82797'
    expect(targetText({ ...row(1, 'x'), target_kind: 'job', target_id: uuid, target_name: 'builder_run' })).toBe('job Run')
    expect(targetText({ ...row(1, 'x'), target_kind: 'run', target_id: uuid, target_name: null })).toBe('run, since removed')
    expect(targetText({ ...row(1, 'x'), target_kind: 'setting', target_id: 'max_builder_jobs', target_name: null })).toBe(
      'setting max_builder_jobs',
    )
    expect(readableDetail({ owner: 'ann', job_id: uuid, sweep_id: 72, nested: { at: [1, 2] } })).toBe(
      'owner ann; nested (at 1, 2)',
    )
  })

  it('says in words which connection was refused, and why', async () => {
    const refused = (id: number, target: object, detail: object) =>
      row(id, 'mcp_refused', { actor_id: null, actor_username: null, target_name: null, ...target, detail })
    const connection = { target_kind: 'mcp_client', target_id: '01a204ad-d3fe-764b-9e22-b1191ca82797', target_name: 'Laptop' }
    renderAt('/admin/audit', {
      [AUDIT]: page([
        refused(4, connection, { reason: 'mcp_revoked', client_id: '0123abcd.access' }),
        refused(3, { target_kind: 'client_id', target_id: 'someone.access' }, { reason: 'mcp_unknown_client' }),
        refused(2, { target_kind: 'address', target_id: '203.0.113.9' }, { reason: 'token_expired' }),
        refused(1, { target_kind: 'mcp_clients', target_id: null }, { reason: 'mcp_others' }),
      ]),
    })
    expect(await screen.findByText('Claude connection Laptop')).toBeInTheDocument()
    expect(screen.getByText('reason the connection was revoked; client id 0123abcd.access')).toBeInTheDocument()
    expect(screen.getByText('unknown Client ID someone.access')).toBeInTheDocument()
    expect(screen.getByText('reason no connection has this Client ID')).toBeInTheDocument()
    expect(screen.getByText('address 203.0.113.9')).toBeInTheDocument()
    expect(screen.getByText('reason the service token had expired')).toBeInTheDocument()
    expect(screen.getByText('other callers')).toBeInTheDocument()
    expect(screen.getByText('reason more callers were refused this hour than the log lists')).toBeInTheDocument()
  })

  it('leaves an event with no actor or target blank', async () => {
    renderAt('/admin/audit', {
      [AUDIT]: page([
        row(9, 'lot_refresh', {
          actor_id: null,
          actor_username: null,
          target_kind: null,
          target_id: null,
          access_email: null,
          address: null,
          detail: null,
        }),
      ]),
    })
    const line = (await screen.findByRole('cell', { name: 'lot_refresh' })).closest('tr') as HTMLElement
    const blank = within(line)
      .getAllByRole('cell')
      .filter((cell) => cell.textContent === '')
    expect(blank).toHaveLength(5)
  })

  it('pages through the log', async () => {
    renderAt('/admin/audit', {
      [AUDIT]: page([row(9, 'user_disabled')], '8', 2),
      [`${AUDIT}&cursor=8`]: page([row(8, 'sign_in')], null, 2),
    })
    expect(await screen.findByText('1 of 2 events')).toBeInTheDocument()
    await userEvent.click(screen.getByRole('button', { name: 'Show more' }))
    expect(await screen.findByRole('cell', { name: 'sign_in' })).toBeInTheDocument()
    expect(screen.getByRole('cell', { name: 'user_disabled' })).toBeInTheDocument()
  })

  it('says when the log is too long to count', async () => {
    renderAt('/admin/audit', { [AUDIT]: page([row(9, 'sign_in')], '8', null) })
    expect(await screen.findByText('1 of more than 10,000 events')).toBeInTheDocument()
  })

  it('filters by action and actor, escaped for the address', async () => {
    const { sent } = renderAt('/admin/audit', {
      [AUDIT]: page([row(9, 'sign_in')]),
      [`${AUDIT}&action=user_disabled&actor=a%26b`]: page([row(4, 'user_disabled')]),
    })
    await screen.findByRole('cell', { name: 'sign_in' })
    await userEvent.type(screen.getByLabelText('Action'), 'user_disabled')
    await userEvent.type(screen.getByLabelText('Actor'), 'a&b')
    await userEvent.click(screen.getByRole('button', { name: 'Filter' }))
    expect(await screen.findByRole('cell', { name: 'user_disabled' })).toBeInTheDocument()
    expect(sent.at(-1)?.path).toBe('/api/v1/admin/audit?limit=100&action=user_disabled&actor=a%26b')
  })
})
