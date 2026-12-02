import { useState } from 'react'
import { useSend } from '../api/queries/admin'
import { sharesKey, useShares } from '../api/queries/results'
import { givenKey, stillChosen, useSendToEach } from '../api/queries/sharing'
import { UserPicker } from '../components/UserPicker'
import { istDateTime } from '../format/time'
import { Problems } from '../pages/admin/Problems'
import { Told } from '../pages/share/Told'
import styles from '../styles/results.module.css'

export function SharePanel({ run }: { run: string }) {
  const [chosen, setChosen] = useState<readonly string[]>([])
  const shares = useShares(run, true)
  const refresh = [sharesKey(run), givenKey]
  const add = useSendToEach(refresh)
  const remove = useSend<string, void>(
    'DELETE',
    (grantee) => `/api/v1/runs/${run}/shares/${grantee}`,
    () => undefined,
    refresh,
  )
  const rows = shares.data?.items ?? []
  function share() {
    const sending = {
      path: `/api/v1/runs/${run}/shares`,
      usernames: chosen,
      body: (username: string) => ({ grantee_username: username }),
      done: (username: string) => `Shared with ${username}`,
    }
    add.mutate(sending, { onSuccess: (outcomes) => setChosen(stillChosen(outcomes)) })
  }
  return (
    <section aria-label="Share" className={styles.panel}>
      <p className={styles.note}>Whoever it is shared with reads the run, cannot change it, and is told in the app.</p>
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
      <UserPicker label="Share with" chosen={chosen} onChange={setChosen} />
      <div className={styles.controls}>
        <button type="button" data-variant="primary" disabled={chosen.length === 0 || add.isPending} onClick={share}>
          Share read-only
        </button>
      </div>
      <Told outcomes={add.data} />
      <Problems error={remove.error} />
    </section>
  )
}
