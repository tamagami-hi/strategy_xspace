import { useState } from 'react'
import { ApiError } from '../../api/client'
import { mcpClientsKey, settingsKey, useAccounts, useMcpClients, useSend } from '../../api/queries/admin'
import type { McpClientRow, NewMcpClient, SettingRow } from '../../api/types/admin'
import { ReadFailure } from '../../components/ReadFailure'
import styles from '../../styles/admin.module.css'
import { AddConnection, Access, Connections, HowToConnect } from './ClaudeParts'
import { useConfirm } from './Confirm'
import { Problems, problemsOf } from './Problems'

const CLIENTS = '/api/v1/admin/mcp-clients'
const SETTINGS = '/api/v1/admin/settings'

function withoutDetails(error: Error | null) {
  return error instanceof ApiError && error.details.length > 0 ? null : error
}

export function AdminClaudePage() {
  const clients = useMcpClients()
  const accounts = useAccounts()
  const { ask, question } = useConfirm()
  const [added, setAdded] = useState<McpClientRow | null>(null)
  const setting = useSend<{ key: string; value: boolean | number | null }, SettingRow>(
    'PUT',
    ({ key }) => `${SETTINGS}/${key}`,
    ({ value }) => ({ value }),
    [mcpClientsKey, settingsKey],
  )
  const add = useSend<NewMcpClient, McpClientRow>('POST', () => CLIENTS, (input) => input, [mcpClientsKey])
  const revoke = useSend<McpClientRow, undefined>(
    'POST',
    (row) => `${CLIENTS}/${row.id}/revoke`,
    () => undefined,
    [mcpClientsKey],
  )
  const data = clients.data
  const rows = data?.items ?? []
  function onSwitch(on: boolean) {
    const words = on
      ? 'Let Claude connect: every live connection can read its user’s work from now on.'
      : 'Stop Claude connecting: every connection is refused until it is turned on again.'
    ask(words, () => setting.mutate({ key: 'mcp_enabled', value: on }))
  }
  function onMost(most: number | null) {
    const words = most === null ? 'no limit' : String(most)
    ask(`Change the most connections to ${words}.`, () => setting.mutate({ key: 'mcp_max_clients', value: most }))
  }
  function onAdd(input: NewMcpClient, done: () => void) {
    add.mutate(input, {
      onSuccess: (row) => {
        setAdded(row)
        done()
      },
    })
  }
  function onRevoke(row: McpClientRow) {
    ask(`Revoke ${row.name}: its next call is refused, and it cannot be turned back on.`, () => revoke.mutate(row))
  }
  return (
    <section className={styles.page} aria-label="Claude connections">
      <ReadFailure what="The connections" query={clients} alone={problemsOf} />
      <p className={styles.lead}>
        Claude reads a user’s strategies, runs and market data through a Cloudflare service token, as that user and
        never as an admin. It changes nothing.
      </p>
      <Problems error={setting.error ?? revoke.error ?? withoutDetails(add.error)} />
      {!clients.isPending && (
        <>
          {data && <Access key={`${data.enabled}-${data.most}`} clients={data} onSwitch={onSwitch} onMost={onMost} />}
          <Connections rows={rows} read={data !== undefined} onRevoke={onRevoke} />
          <AddConnection accounts={accounts.data?.items ?? []} error={add.error} onAdd={onAdd} />
        </>
      )}
      {added && <HowToConnect row={added} origin={window.location.origin} />}
      {question}
    </section>
  )
}
