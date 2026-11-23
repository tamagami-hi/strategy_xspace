import { Link } from '@tanstack/react-router'
import { type FormEvent, useState } from 'react'
import { useAccounts, useSend, usersKey } from '../../api/queries/admin'
import type { AccountIssued, AdminAccount } from '../../api/types/admin'
import { istDateTime } from '../../format/time'
import styles from '../../styles/admin.module.css'
import { useConfirm } from './Confirm'
import { Fields, Panel, Submit } from './Panel'
import { bytesText } from './format'
import { Problems, field } from './Problems'
import { type Issued, UserActions } from './UserActions'
import { WideTable } from './WideTable'
interface NewAccount {
  username: string
}
function stateText(account: AdminAccount) {
  if (!account.active) {
    return 'disabled'
  }
  return account.must_change_password ? 'first password not changed' : 'active'
}
function quotaText(account: AdminAccount) {
  return account.storage_quota_bytes === null ? 'default' : bytesText(account.storage_quota_bytes)
}
function AccountLine({ account, onManage }: { account: AdminAccount; onManage: () => void }) {
  return (
    <tr>
      <td>
        <Link to="/admin/users/$id" params={{ id: account.id }}>
          {account.username}
        </Link>
      </td>
      <td>{account.role}</td>
      <td>{stateText(account)}</td>
      <td>{account.last_login_ts === null ? '' : istDateTime(account.last_login_ts)}</td>
      <td>{quotaText(account)}</td>
      <td>
        {account.role === 'admin' ? (
          <span className={styles.note}>changes only on the VPS</span>
        ) : (
          <button type="button" onClick={onManage}>
            Manage {account.username}
          </button>
        )}
      </td>
    </tr>
  )
}
export function AdminUsersPage() {
  const accounts = useAccounts()
  const { ask, question } = useConfirm()
  const create = useSend<NewAccount, AccountIssued>('POST', () => '/api/v1/admin/users', (input) => input, [usersKey])
  const [issued, setIssued] = useState<Issued | null>(null)
  const [managing, setManaging] = useState<string | null>(null)
  function submit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault()
    const form = new FormData(event.currentTarget)
    const input = { username: field(form, 'username') }
    ask(`Create the account ${input.username}.`, () =>
      create.mutate(input, {
        onSuccess: (done) =>
          setIssued({
            password: done.one_time_password,
            told: `The first password of ${done.user.username}, shown only now:`,
          }),
      }),
    )
  }
  const rows = accounts.data?.items ?? []
  const chosen = rows.find((account) => account.id === managing)
  return (
    <section className={styles.page} aria-label="Users">
      <form className={styles.form} onSubmit={submit} aria-label="Create a user">
        <h2>Create a user</h2>
        <Fields>
          <label>
            Username
            <input name="username" required />
          </label>
        </Fields>
        <Submit>
          <button type="submit" data-variant="primary" disabled={create.isPending}>
            Create the user
          </button>
        </Submit>
      </form>
      <Problems error={accounts.error ?? create.error} />
      {issued && (
        <p role="status">
          {issued.told} <code className={styles.secret}>{issued.password}</code>
        </p>
      )}
      <Panel title="Users">
        <WideTable>
          <thead>
            <tr>
              <th>Username</th>
              <th>Role</th>
              <th>State</th>
              <th>Last sign-in</th>
              <th>Quota</th>
              <th />
            </tr>
          </thead>
          <tbody>
            {rows.map((account) => (
              <AccountLine key={account.id} account={account} onManage={() => setManaging(account.id)} />
            ))}
          </tbody>
        </WideTable>
      </Panel>
      {chosen && <UserActions key={chosen.id} account={chosen} onIssued={setIssued} />}
      {question}
    </section>
  )
}
