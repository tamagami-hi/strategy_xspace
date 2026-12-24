import { Link } from '@tanstack/react-router'
import { type FormEvent, type ReactNode, useState } from 'react'
import { ApiError } from '../../api/client'
import type { AdminAccount, McpClientRow, McpClients, NewMcpClient } from '../../api/types/admin'
import { reasonName } from '../../format/reasons'
import { istDateTime } from '../../format/time'
import styles from '../../styles/admin.module.css'
import { writeKept } from '../shell/kept'
import { Fields, Panel, Submit } from './Panel'
import { WideTable } from './WideTable'

const WHOLE = '[0-9]{1,9}'
const BLANK: NewMcpClient = { name: '', user_id: '', client_id: '' }
const CALLS = 'mcp_called'
const REFUSALS = 'mcp_refused'
export const NOT_CONFIGURED =
  "The server's .env lacks SSP_MCP_ACCESS_AUD, so nobody can connect until it is set."
export const WHERE_THE_ID_IS =
  'In Cloudflare, Access controls, Service credentials: create a service token and copy its Client ID. Never paste the secret here.'

export function fieldProblem(error: Error | null, path: string) {
  if (!(error instanceof ApiError)) {
    return ''
  }
  return error.details
    .filter((detail) => detail.path === path)
    .map((detail) => detail.problem)
    .join('; ')
}

function problemId(path: string) {
  return `claude-${path}-problem`
}

function described(error: Error | null, path: string) {
  return fieldProblem(error, path) === '' ? undefined : problemId(path)
}

function FieldProblem({ error, path }: { error: Error | null; path: string }) {
  const text = fieldProblem(error, path)
  return text === '' ? null : (
    <span id={problemId(path)} className={styles.fieldProblem} role="alert">
      {text}
    </span>
  )
}

export function Access({
  clients,
  onSwitch,
  onMost,
}: {
  clients: McpClients
  onSwitch: (on: boolean) => void
  onMost: (most: number | null) => void
}) {
  const [typed, setTyped] = useState(clients.most === null ? '' : String(clients.most))
  function submit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault()
    const text = typed.trim()
    onMost(text === '' ? null : Number(text))
  }
  const most = clients.most === null ? 'no limit' : String(clients.most)
  return (
    <Panel title="Who may connect">
      {!clients.configured && <p className={styles.problem}>{NOT_CONFIGURED}</p>}
      <p className={styles.lead}>
        Claude may connect: {clients.enabled ? 'on' : 'off'}. Live connections: {clients.active}, most {most}.
      </p>
      <div className={styles.tools}>
        <button type="button" onClick={() => onSwitch(!clients.enabled)}>
          {clients.enabled ? 'Stop Claude connecting' : 'Let Claude connect'}
        </button>
      </div>
      <form className={styles.tools} onSubmit={submit} aria-label="Change the most connections">
        <label>
          Most connections
          <input inputMode="numeric" pattern={WHOLE} value={typed} onChange={(event) => setTyped(event.target.value)} />
        </label>
        <button type="submit">Change</button>
      </form>
      <p className={styles.formHelp}>Empty means no limit. Lowering it revokes nobody; it only stops new ones.</p>
    </Panel>
  )
}

function used(row: McpClientRow) {
  if (row.last_used_ts === null) {
    return 'never'
  }
  return row.last_address === null ? istDateTime(row.last_used_ts) : `${istDateTime(row.last_used_ts)}, ${row.last_address}`
}

function AuditLink({ action, children }: { action: string; children: ReactNode }) {
  function keep() {
    const filter = { action, actor: '' }
    writeKept('admin:audit:filter', filter)
    writeKept('admin:audit:draft', filter)
  }
  return (
    <Link to="/admin/audit" onClick={keep}>
      {children}
    </Link>
  )
}

function Refused({ row: { last_refused: last } }: { row: McpClientRow }) {
  if (!last) {
    return 'not refused'
  }
  return (
    <AuditLink action={REFUSALS}>
      {istDateTime(last.ts)}, {reasonName(last.reason)}
    </AuditLink>
  )
}

export function Connections({
  rows,
  read,
  onRevoke,
}: {
  rows: McpClientRow[]
  read: boolean
  onRevoke: (row: McpClientRow) => void
}) {
  const [revoked, setRevoked] = useState(false)
  const shown = rows.filter((row) => revoked || row.revoked_ts === null)
  const anyRevoked = rows.some((row) => row.revoked_ts !== null)
  return (
    <Panel title="Connections" count={rows.filter((row) => row.revoked_ts === null).length}>
      {anyRevoked && (
        <label className={styles.tools}>
          <input type="checkbox" checked={revoked} onChange={(event) => setRevoked(event.target.checked)} />
          Show revoked
        </label>
      )}
      {shown.length === 0 ? (
        <p className={styles.note}>{read ? 'No connection is added yet' : ''}</p>
      ) : (
        <WideTable>
          <thead>
            <tr>
              <th>Name</th>
              <th>User</th>
              <th>Client ID</th>
              <th>Added</th>
              <th>Last used</th>
              <th>Calls, last 24 hours</th>
              <th>Last refused</th>
              <th />
            </tr>
          </thead>
          <tbody>
            {shown.map((row) => (
              <tr key={row.id}>
                <td>
                  <AuditLink action={CALLS}>{row.name}</AuditLink>
                </td>
                <td>{row.user.username}</td>
                <td>
                  <code className={styles.secret}>{row.client_id}</code>
                </td>
                <td>
                  {istDateTime(row.created_ts)}, {row.created_by.username}
                </td>
                <td>{used(row)}</td>
                <td>{row.calls_24h}</td>
                <td>
                  <Refused row={row} />
                </td>
                <td>
                  {row.revoked_ts === null ? (
                    <button type="button" aria-label={`Revoke ${row.name}`} onClick={() => onRevoke(row)}>
                      Revoke
                    </button>
                  ) : (
                    `revoked ${istDateTime(row.revoked_ts)}`
                  )}
                </td>
              </tr>
            ))}
          </tbody>
        </WideTable>
      )}
      <p className={styles.formHelp}>
        A refused connection is written down at most once an hour for each reason. Refusals of a caller that is no connection
        here are in the <AuditLink action={REFUSALS}>audit log</AuditLink> alone.
      </p>
    </Panel>
  )
}

export function AddConnection({
  accounts,
  error,
  onAdd,
}: {
  accounts: AdminAccount[]
  error: Error | null
  onAdd: (input: NewMcpClient, done: () => void) => void
}) {
  const [draft, setDraft] = useState(BLANK)
  function submit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault()
    onAdd(
      { name: draft.name.trim(), user_id: draft.user_id, client_id: draft.client_id.trim() },
      () => setDraft(BLANK),
    )
  }
  return (
    <form className={styles.form} onSubmit={submit} aria-label="Add a connection">
      <h2>Add a connection</h2>
      <Fields>
        <label>
          Name
          <input
            required
            aria-label="Name"
            aria-describedby={described(error, 'name')}
            value={draft.name}
            onChange={(event) => setDraft({ ...draft, name: event.target.value })}
          />
          <FieldProblem error={error} path="name" />
        </label>
        <label>
          User
          <select
            required
            aria-label="User"
            aria-describedby={described(error, 'user_id')}
            value={draft.user_id} onChange={(event) => setDraft({ ...draft, user_id: event.target.value })}>
            <option value="">Choose a user</option>
            {accounts
              .filter((account) => account.active)
              .map((account) => (
                <option key={account.id} value={account.id}>
                  {account.username}
                </option>
              ))}
          </select>
          <FieldProblem error={error} path="user_id" />
        </label>
        <label>
          Client ID
          <input
            required
            autoComplete="off"
            aria-label="Client ID"
            aria-describedby={described(error, 'client_id')}
            value={draft.client_id}
            onChange={(event) => setDraft({ ...draft, client_id: event.target.value })}
          />
          <FieldProblem error={error} path="client_id" />
        </label>
      </Fields>
      <p className={styles.formHelp}>{WHERE_THE_ID_IS}</p>
      <Submit>
        <button type="submit" data-variant="primary">
          Add the connection
        </button>
      </Submit>
    </form>
  )
}

export function connectCommand(origin: string, clientId: string) {
  const server = {
    type: 'http',
    url: `${origin}/api/mcp`,
    headers: { 'CF-Access-Client-Id': clientId, 'CF-Access-Client-Secret': '${SSP_MCP_CLIENT_SECRET}' },
  }
  return `claude mcp add-json --scope user strategy-space '${JSON.stringify(server)}'`
}

export function HowToConnect({ row, origin }: { row: McpClientRow; origin: string }) {
  return (
    <Panel title={`Connect Claude Code as ${row.name}`}>
      <p className={styles.lead}>
        Put the token's secret in SSP_MCP_CLIENT_SECRET on the computer that runs Claude Code, then run:
      </p>
      <pre className={styles.command}>{connectCommand(origin, row.client_id)}</pre>
      <p className={styles.formHelp}>
        The single quotes keep the secret out of Claude's settings file. <Link to="/docs" hash="claude">Connect Claude</Link>{' '}
        covers claude.ai and the Claude apps too.
      </p>
    </Panel>
  )
}
