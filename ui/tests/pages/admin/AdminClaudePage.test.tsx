import { screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it } from 'vitest'
import { mcpClientsKey } from '../../../src/api/queries/admin'
import type { McpClientRow, McpClients } from '../../../src/api/types/admin'
import { connectCommand } from '../../../src/pages/admin/ClaudeParts'
import { renderAt } from '../../support/routed'
import { type Later, type Route, changes, confirmChange, held, json } from './serve'

const CLIENTS = '/api/v1/admin/mcp-clients'
const LIST = `GET ${CLIENTS}?limit=500`
const ANN = { id: 'u-ann', username: 'ann' }
const ADMIN = { id: 'u1', username: 'admin' }
const ACCOUNTS = {
  items: [
    { ...ANN, role: 'user', active: true, must_change_password: false, created_ts: 0, last_login_ts: null },
    { id: 'u-gone', username: 'gone', role: 'user', active: false, must_change_password: false, created_ts: 0, last_login_ts: null },
  ],
  next_cursor: null,
  total: 2,
}

function connection(name: string, revoked = false): McpClientRow {
  return {
    id: `c-${name}`,
    name,
    user: ANN,
    client_id: `${name.toLowerCase()}.access`,
    created_ts: 1_793_449_800_000,
    created_by: ADMIN,
    last_used_ts: revoked ? null : 1_793_449_800_000,
    last_address: revoked ? null : '203.0.113.9',
    calls_24h: revoked ? 0 : 7,
    revoked_ts: revoked ? 1_793_449_900_000 : null,
  }
}

function listed(items: McpClientRow[], more: Partial<McpClients> = {}): McpClients {
  return {
    configured: true,
    enabled: true,
    most: 3,
    active: items.filter((row) => row.revoked_ts === null).length,
    items,
    next_cursor: null,
    total: items.length,
    ...more,
  }
}

function open(list: McpClients, routes: Record<string, Route | Later> = {}) {
  return renderAt('/admin/claude', {
    [LIST]: json(list),
    'GET /api/v1/admin/users?limit=500': json(ACCOUNTS),
    ...routes,
  })
}

function refusal(code: string, message: string, details: { path: string; problem: string }[] = [], status = 400) {
  return json({ error: { code, message, details } }, status)
}

describe('AdminClaudePage', () => {
  it('shows the switch, the limit and each connection with its use', async () => {
    open(listed([connection('Laptop'), connection('Old', true)]))
    expect(await screen.findByText(/Claude may connect: on\. Live connections: 1, most 3\./)).toBeInTheDocument()
    const row = screen.getByRole('link', { name: 'Laptop' }).closest('tr') as HTMLElement
    expect(within(row).getByText('laptop.access')).toBeInTheDocument()
    expect(within(row).getByText('2026-10-31 18:00, 203.0.113.9')).toBeInTheDocument()
    expect(within(row).getByText('7')).toBeInTheDocument()
    expect(screen.queryByRole('link', { name: 'Old' })).not.toBeInTheDocument()
    await userEvent.click(screen.getByLabelText('Show revoked'))
    expect(screen.getByRole('link', { name: 'Old' })).toBeInTheDocument()
    expect(screen.getByRole('link', { name: 'Laptop' })).toHaveAttribute('href', '/admin/audit')
  })

  it('says when and why a connection was last refused, and opens the log at the refusals', async () => {
    const off = { ...connection('Laptop'), last_refused: { ts: 1_793_449_800_000, reason: 'mcp_off' } }
    const gone = { ...connection('Old', true), last_refused: { ts: 1_793_453_400_000, reason: 'mcp_revoked' } }
    open(listed([off, connection('Desk'), gone]), { 'GET /api/v1/admin/audit?limit=100&action=mcp_refused': json({ items: [], next_cursor: null, total: 0 }) })
    const rowOf = async (name: string) => (await screen.findByRole('link', { name })).closest('tr') as HTMLElement
    const refused = '2026-10-31 18:00, Claude is switched off for everyone'
    expect(within(await rowOf('Laptop')).getByRole('link', { name: refused })).toBeInTheDocument()
    expect(within(await rowOf('Desk')).getByText('not refused')).toBeInTheDocument()
    await userEvent.click(screen.getByLabelText('Show revoked'))
    const revoked = '2026-10-31 19:00, the connection was revoked'
    await userEvent.click(within(await rowOf('Old')).getByRole('link', { name: revoked }))
    expect(await screen.findByText('No event is recorded')).toBeInTheDocument()
    expect(screen.getByLabelText('Action')).toHaveValue('mcp_refused')
  })

  it('turns Claude off and changes the limit, each behind Confirm', async () => {
    const { sent } = open(listed([connection('Laptop')]), {
      'PUT /api/v1/admin/settings/mcp_enabled': json({ key: 'mcp_enabled', value: false }),
      'PUT /api/v1/admin/settings/mcp_max_clients': json({ key: 'mcp_max_clients', value: null }),
    })
    await userEvent.click(await screen.findByRole('button', { name: 'Stop Claude connecting' }))
    expect(changes(sent)).toEqual([])
    await confirmChange('every connection is refused')
    await waitFor(() => expect(changes(sent)).toHaveLength(1))
    expect(changes(sent)[0]).toMatchObject({ path: '/api/v1/admin/settings/mcp_enabled', body: { value: false } })
    const most = screen.getByLabelText('Most connections')
    await userEvent.clear(most)
    await userEvent.click(screen.getByRole('button', { name: 'Change' }))
    await confirmChange('Change the most connections to no limit.')
    await waitFor(() => expect(changes(sent)).toHaveLength(2))
    expect(changes(sent)[1]).toMatchObject({ body: { value: null } })
  })

  it('adds a connection for an active user and then says how to connect', async () => {
    const added = connection('Desk')
    const { sent } = open(listed([]), { [`POST ${CLIENTS}`]: json(added, 201) })
    expect(await screen.findByText('No connection is added yet')).toBeInTheDocument()
    expect(screen.getByText(/Never paste the secret here\./)).toBeInTheDocument()
    expect(screen.queryByRole('option', { name: 'gone' })).not.toBeInTheDocument()
    const form = screen.getByRole('form', { name: 'Add a connection' })
    await userEvent.type(within(form).getByLabelText('Name'), ' Desk ')
    await userEvent.selectOptions(within(form).getByLabelText('User'), 'u-ann')
    await userEvent.type(within(form).getByLabelText('Client ID'), 'desk.access')
    await userEvent.click(within(form).getByRole('button', { name: 'Add the connection' }))
    await waitFor(() => expect(changes(sent)).toHaveLength(1))
    expect(changes(sent)[0].body).toEqual({ name: 'Desk', user_id: 'u-ann', client_id: 'desk.access' })
    const command = await screen.findByText(/claude mcp add-json/)
    expect(command.textContent).toBe(connectCommand(window.location.origin, 'desk.access'))
    expect(command.textContent).toContain('${SSP_MCP_CLIENT_SECRET}')
    expect(command.textContent).toContain(`${window.location.origin}/api/mcp`)
    expect(screen.getByRole('link', { name: 'Connect Claude' })).toHaveAttribute('href', '/docs#claude')
  })

  it('puts each refusal by the field it belongs to', async () => {
    open(listed([]), {
      [`POST ${CLIENTS}`]: refusal('validation_failed', 'the connection is refused', [
        { path: 'name', problem: '1 to 60 characters' },
        { path: 'client_id', problem: "this is the token's secret; paste its Client ID" },
      ]),
    })
    const form = await screen.findByRole('form', { name: 'Add a connection' })
    await userEvent.type(within(form).getByLabelText('Name'), 'x')
    await userEvent.selectOptions(within(form).getByLabelText('User'), 'u-ann')
    await userEvent.type(within(form).getByLabelText('Client ID'), 'cfast_x')
    await userEvent.click(within(form).getByRole('button', { name: 'Add the connection' }))
    const name = within(form).getByLabelText('Name').closest('label') as HTMLElement
    const client = within(form).getByLabelText('Client ID').closest('label') as HTMLElement
    expect(await within(name).findByText('1 to 60 characters')).toBeInTheDocument()
    expect(within(client).getByText("this is the token's secret; paste its Client ID")).toBeInTheDocument()
  })

  it('says when the limit is reached', async () => {
    open(listed([connection('Laptop')], { most: 1 }), {
      [`POST ${CLIENTS}`]: refusal('limit_reached', '1 connections are live, the most allowed; revoke one or raise the limit', [], 409),
    })
    const form = await screen.findByRole('form', { name: 'Add a connection' })
    await userEvent.type(within(form).getByLabelText('Name'), 'Desk')
    await userEvent.selectOptions(within(form).getByLabelText('User'), 'u-ann')
    await userEvent.type(within(form).getByLabelText('Client ID'), 'desk.access')
    await userEvent.click(within(form).getByRole('button', { name: 'Add the connection' }))
    expect(await screen.findByText(/the most allowed; revoke one or raise the limit/)).toBeInTheDocument()
  })

  it('says nobody can connect while the server is not configured', async () => {
    open(listed([], { configured: false, enabled: false }))
    expect(await screen.findByText(/lacks SSP_MCP_ACCESS_AUD, so nobody can connect/)).toBeInTheDocument()
    expect(screen.getByRole('button', { name: 'Let Claude connect' })).toBeInTheDocument()
  })

  it('revokes a connection behind Confirm', async () => {
    const { sent } = open(listed([connection('Laptop')]), {
      [`POST ${CLIENTS}/c-Laptop/revoke`]: () => new Response(null, { status: 204 }),
    })
    await userEvent.click(await screen.findByRole('button', { name: 'Revoke Laptop' }))
    await confirmChange('Revoke Laptop')
    await waitFor(() => expect(changes(sent)).toHaveLength(1))
    expect(changes(sent)[0]).toMatchObject({ method: 'POST', path: `${CLIENTS}/c-Laptop/revoke` })
  })

  it('draws its panels only once the connections are read, so nothing shifts below them', async () => {
    const later = held()
    open(listed([]), { [LIST]: later.route })
    expect(await screen.findByText(/It changes nothing\./)).toBeInTheDocument()
    expect(screen.queryByRole('form', { name: 'Add a connection' })).not.toBeInTheDocument()
    expect(screen.queryByRole('heading', { name: 'Connections' })).not.toBeInTheDocument()
    later.answer(listed([]))
    expect(await screen.findByRole('form', { name: 'Add a connection' })).toBeInTheDocument()
    expect(screen.getByText(/Claude may connect: on\./)).toBeInTheDocument()
  })

  it('keeps what was shown when a later read fails', async () => {
    let reads = 0
    const { client } = open(listed([connection('Laptop')]), {
      [LIST]: () => {
        reads += 1
        return reads === 1
          ? Response.json(listed([connection('Laptop')]))
          : Response.json({ error: { code: 'internal', message: 'internal error' } }, { status: 500 })
      },
    })
    expect(await screen.findByRole('link', { name: 'Laptop' })).toBeInTheDocument()
    await client.invalidateQueries({ queryKey: mcpClientsKey })
    await waitFor(() => expect(reads).toBe(2))
    expect(await screen.findByRole('link', { name: 'Laptop' })).toBeInTheDocument()
    expect(screen.getByText(/The connections/)).toBeInTheDocument()
  })
})
