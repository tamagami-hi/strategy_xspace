import { type FormEvent, useState } from 'react'
import { useAccounts, useSend, usersKey } from '../../api/queries/admin'
import type { Account } from '../../api/types'
import styles from '../../styles/admin.module.css'
import { Problems, field } from './Problems'
import { RateReminder } from './RateReminder'
interface NewAccount {
  username: string
  email: string
}
interface Created {
  user: Account
  one_time_password: string
}
export function AdminUsersPage() {
  const accounts = useAccounts()
  const create = useSend<NewAccount, Created>('POST', () => '/api/v1/admin/users', (input) => input, [usersKey])
  const [created, setCreated] = useState<Created | null>(null)
  function submit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault()
    const form = new FormData(event.currentTarget)
    create.mutate({ username: field(form, 'username'), email: field(form, 'email') }, { onSuccess: setCreated })
  }
  return (
    <section className={styles.page} aria-label="Users">
      <RateReminder />
      <h2>Users</h2>
      <form className={styles.form} onSubmit={submit} aria-label="Create a user">
        <label>
          Username
          <input name="username" required />
        </label>
        <label>
          Google email
          <input name="email" type="email" required />
        </label>
        <button type="submit" disabled={create.isPending}>
          Create the user
        </button>
      </form>
      <Problems error={create.error} />
      {created && (
        <p role="status">
          The first password of {created.user.username}, shown only now:{' '}
          <code className={styles.secret}>{created.one_time_password}</code>
        </p>
      )}
      <table className={styles.table}>
        <thead>
          <tr>
            <th>Username</th>
            <th>Email</th>
            <th>Role</th>
            <th>State</th>
          </tr>
        </thead>
        <tbody>
          {accounts.data?.items.map((account) => (
            <tr key={account.id}>
              <td>{account.username}</td>
              <td>{account.email}</td>
              <td>{account.role}</td>
              <td>{account.must_change_password ? 'first password not changed' : account.active ? 'active' : 'disabled'}</td>
            </tr>
          ))}
        </tbody>
      </table>
    </section>
  )
}
