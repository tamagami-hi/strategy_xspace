import { useState } from 'react'
import { useDirectory } from '../api/queries/sharing'
import { Problems } from '../pages/admin/Problems'
import styles from '../styles/share.module.css'

function chosenLine(chosen: readonly string[]) {
  return chosen.length === 0 ? 'Nobody chosen' : `${chosen.length} chosen: ${chosen.join(', ')}`
}

export function UserPicker({
  label,
  chosen,
  onChange,
}: {
  label: string
  chosen: readonly string[]
  onChange: (chosen: readonly string[]) => void
}) {
  const directory = useDirectory()
  const [query, setQuery] = useState('')
  const words = query.trim().toLowerCase()
  const users = directory.data?.items ?? []
  const shown = users.filter((user) => user.username.includes(words))
  function toggle(username: string) {
    onChange(chosen.includes(username) ? chosen.filter((each) => each !== username) : [...chosen, username])
  }
  return (
    <fieldset className={styles.picker}>
      <legend>{label}</legend>
      <input
        type="search"
        aria-label="Find a user"
        placeholder="Find a user"
        value={query}
        onChange={(event) => setQuery(event.target.value)}
      />
      <div className={styles.pickBox}>
        {shown.length > 0 && (
          <ul className={styles.pickList}>
            {shown.map((user) => (
              <li key={user.id}>
                <label>
                  <input type="checkbox" checked={chosen.includes(user.username)} onChange={() => toggle(user.username)} />
                  {user.username}
                </label>
              </li>
            ))}
          </ul>
        )}
        {directory.isPending && <p className={styles.note}>Reading the users…</p>}
        {directory.isSuccess && shown.length === 0 && (
          <p className={styles.note}>{users.length === 0 ? 'No other active user' : 'No user matches'}</p>
        )}
        <Problems error={directory.error} />
      </div>
      <p className={styles.chosen} aria-live="polite">
        {chosenLine(chosen)}
      </p>
    </fieldset>
  )
}
