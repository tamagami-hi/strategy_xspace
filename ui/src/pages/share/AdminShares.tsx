import { useState } from 'react'
import { useAccounts } from '../../api/queries/admin'
import { useAdminShares } from '../../api/queries/sharing'
import { Choose } from '../../builder/fields'
import { ReadFailure } from '../../components/ReadFailure'
import styles from '../../styles/admin.module.css'
import { Panel } from '../admin/Panel'
import { GivenTable } from './GivenTable'

const EVERY = 'Every share and copy'

export function AdminShares({ me }: { me: string }) {
  const [user, setUser] = useState('')
  const accounts = useAccounts()
  const shares = useAdminShares(user, true)
  const rows = shares.data?.items ?? []
  const options = [['', 'Everyone'] as const, ...(accounts.data?.items ?? []).map((account) => [account.id, account.username] as const)]
  return (
    <Panel title={EVERY} count={shares.data ? `${rows.length} listed` : undefined}>
      <p className={styles.note}>Between all users. Stopping a run's share tells its owner and the user it was shared with.</p>
      <div className={styles.tools}>
        <Choose label="Shared by or with" value={user} options={options} onChange={setUser} />
      </div>
      <ReadFailure what="Every share and copy" query={shares} />
      <GivenTable label={EVERY} rows={rows} admin me={me} empty="No share or copy between any users" />
    </Panel>
  )
}
