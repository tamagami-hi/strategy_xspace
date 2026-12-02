import { useMe } from '../../api/queries/admin'
import { useGiven } from '../../api/queries/sharing'
import { ReadFailure } from '../../components/ReadFailure'
import styles from '../../styles/admin.module.css'
import { Panel } from '../admin/Panel'
import { PageHeader } from '../shell/PageHeader'
import { AdminShares } from './AdminShares'
import { GivenTable } from './GivenTable'
import { ShareForm } from './ShareForm'

const GIVEN = 'What you shared and gave'

export function SharePage() {
  const user = useMe().data?.user
  const given = useGiven()
  const rows = given.data?.items ?? []
  return (
    <section className={styles.page} aria-label="Share">
      <PageHeader title="Share" />
      <p className={styles.lead}>
        Share a run read-only, or give a copy of a strategy, to the users you pick. Each is told by the bell.
      </p>
      <ShareForm />
      <Panel title={GIVEN} count={given.data ? `${rows.length} listed` : undefined}>
        <ReadFailure what="What you shared and gave" query={given} />
        <GivenTable
          label={GIVEN}
          rows={rows}
          admin={false}
          me={user?.username ?? ''}
          empty={given.isPending ? 'Reading what you shared…' : 'Nothing shared or given yet'}
        />
      </Panel>
      {user?.role === 'admin' && <AdminShares me={user.username} />}
    </section>
  )
}
