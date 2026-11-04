import { type FormEvent, useState } from 'react'
import { useSend, usersKey } from '../../api/queries/admin'
import type { AccountChange, AccountIssued, AdminAccount } from '../../api/types/admin'
import styles from '../../styles/admin.module.css'
import { useConfirm } from './Confirm'
import { BYTES_PER_GIB } from './format'
import { Problems } from './Problems'
import { SignIns } from './SignIns'

const GIB_PATTERN = '[0-9]+(\\.[0-9]+)?'

export interface Issued {
  password: string
  told: string
}

function quotaGib(account: AdminAccount) {
  return account.storage_quota_bytes === null ? '' : String(account.storage_quota_bytes / BYTES_PER_GIB)
}

export function UserActions({ account, onIssued }: { account: AdminAccount; onIssued: (issued: Issued) => void }) {
  const { ask, question } = useConfirm()
  const path = `/api/v1/admin/users/${account.id}`
  const change = useSend<AccountChange, AdminAccount>('PATCH', () => path, (input) => input, [usersKey])
  const reset = useSend<undefined, AccountIssued>('POST', () => `${path}/reset-password`, () => undefined, [usersKey])
  const [email, setEmail] = useState(account.email)
  const [quota, setQuota] = useState(quotaGib(account))
  const name = account.username

  function toggle() {
    const told = account.active ? `Disable ${name}: their sessions end at once.` : `Enable ${name}.`
    ask(told, () => change.mutate({ active: !account.active }))
  }
  function resetPassword() {
    ask(`Reset the password of ${name}: their sessions end at once and they must change the new one.`, () =>
      reset.mutate(undefined, {
        onSuccess: (done) =>
          onIssued({ password: done.one_time_password, told: `The new password of ${done.user.username}, shown only now:` }),
      }),
    )
  }
  function rebind(event: FormEvent<HTMLFormElement>) {
    event.preventDefault()
    const bound = email.trim()
    ask(`Rebind ${name} from ${account.email} to ${bound}: their sessions end at once.`, () => change.mutate({ email: bound }))
  }
  function setStorage(event: FormEvent<HTMLFormElement>) {
    event.preventDefault()
    const typed = quota.trim()
    if (typed === '') {
      ask(`Put ${name} back on the default storage quota.`, () => change.mutate({ storage_quota_bytes: null }))
      return
    }
    const bytes = Math.round(Number(typed) * BYTES_PER_GIB)
    ask(`Set the storage quota of ${name} to ${typed} GiB.`, () => change.mutate({ storage_quota_bytes: bytes }))
  }

  return (
    <fieldset className={styles.panel}>
      <legend>Manage {name}</legend>
      <div className={styles.actions}>
        <button type="button" onClick={toggle}>
          {account.active ? 'Disable' : 'Enable'} {name}
        </button>
        <button type="button" onClick={resetPassword}>
          Reset the password of {name}
        </button>
      </div>
      <form className={styles.tools} onSubmit={rebind} aria-label={`Rebind the email of ${name}`}>
        <label>
          Bound Google email
          <input type="email" required value={email} onChange={(event) => setEmail(event.target.value)} />
        </label>
        <button type="submit">Rebind the email</button>
      </form>
      <form className={styles.tools} onSubmit={setStorage} aria-label={`Set the quota of ${name}`}>
        <label>
          Storage quota, GiB
          <input inputMode="decimal" pattern={GIB_PATTERN} value={quota} onChange={(event) => setQuota(event.target.value)} />
        </label>
        <button type="submit">Set the quota</button>
        <p className={styles.note}>Empty falls back to the default.</p>
      </form>
      <Problems error={change.error ?? reset.error} />
      <SignIns username={name} />
      {question}
    </fieldset>
  )
}
