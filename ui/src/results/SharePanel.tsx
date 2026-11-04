import { type FormEvent, useState } from 'react'
import { ApiError } from '../api/client'
import { useSend } from '../api/queries/admin'
import { type ShareRow, sharesKey, useShares } from '../api/queries/results'
import { Text } from '../builder/fields'
import { istDateTime } from '../format/time'
import { Problems } from '../pages/admin/Problems'
import styles from '../styles/results.module.css'

function Refusal({ error }: { error: Error | null }) {
  if (error instanceof ApiError && error.status === 404) {
    return (
      <p role="alert" className={styles.problem}>
        No active account has that username
      </p>
    )
  }
  return <Problems error={error} />
}

export function SharePanel({ run }: { run: string }) {
  const [username, setUsername] = useState('')
  const shares = useShares(run, true)
  const key = [sharesKey(run)]
  const add = useSend<string, ShareRow>(
    'POST',
    () => `/api/v1/runs/${run}/shares`,
    (grantee) => ({ grantee_username: grantee }),
    key,
  )
  const remove = useSend<string, void>('DELETE', (grantee) => `/api/v1/runs/${run}/shares/${grantee}`, () => undefined, key)
  const rows = shares.data?.items ?? []
  function submit(event: FormEvent) {
    event.preventDefault()
    add.mutate(username.trim(), { onSuccess: () => setUsername('') })
  }
  return (
    <section aria-label="Share" className={styles.panel}>
      <h3>Share</h3>
      <p className={styles.note}>Whoever it is shared with reads the run and cannot change it.</p>
      {shares.data && rows.length === 0 && <p className={styles.note}>Shared with nobody yet</p>}
      {rows.length > 0 && (
        <ul className={styles.adjustments} aria-label="Shared with">
          {rows.map(({ grantee, created_ts: created }) => (
            <li key={grantee.id} className={styles.shared}>
              <span>{grantee.username}</span>
              <span className={styles.note}>since {istDateTime(created)}</span>
              <button type="button" onClick={() => remove.mutate(grantee.id)}>
                Remove {grantee.username}
              </button>
            </li>
          ))}
        </ul>
      )}
      <form className={styles.controls} onSubmit={submit}>
        <Text label="Username" value={username} onChange={setUsername} />
        <button type="submit" disabled={username.trim() === '' || add.isPending}>
          Share with them
        </button>
      </form>
      <Refusal error={add.error} />
      <Problems error={remove.error} />
    </section>
  )
}
