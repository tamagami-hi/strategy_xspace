import { Link, useParams } from '@tanstack/react-router'
import { useStoredVersion, useStrategyAccess, useStrategyDetail } from '../../api/queries/strategies'
import type { StrategyFull } from '../../api/types/strategies'
import { Refusal } from '../../builder/DocumentParts'
import { istDateTime } from '../../format/time'
import styles from '../../styles/builder.module.css'
import { HoldoutPanel } from './HoldoutPanel'
import { GiveCopy, KeepOrDelete } from './StrategyActions'
import { VersionPanel } from './VersionPanel'

function Versions({ detail, shown }: { detail: StrategyFull; shown: number }) {
  return (
    <ul className={styles.versions} aria-label="Versions">
      {detail.versions.map(({ version, created_ts: created }) => (
        <li key={version}>
          <Link
            to="/strategies/$id/v/$version"
            params={{ id: detail.id, version: String(version) }}
            aria-current={version === shown ? 'page' : undefined}
          >
            Version {version}
          </Link>{' '}
          <span className={styles.note}>{istDateTime(created)}</span>
        </li>
      ))}
    </ul>
  )
}

function Heading({ detail, shown, owner }: { detail: StrategyFull; shown: number; owner: boolean }) {
  const search = { strategy: detail.id, version: shown }
  return (
    <>
      <h2>{detail.name}</h2>
      {detail.description && <p>{detail.description}</p>}
      {detail.archived && <p className={styles.note}>Archived</p>}
      {detail.copied_from && (
        <p className={styles.note}>
          A copy of version {detail.copied_from.version} from {detail.copied_from.owner_username ?? 'an account now gone'}
        </p>
      )}
      <Versions detail={detail} shown={shown} />
      {owner && (
        <div className={styles.actions}>
          <Link to="/runs/new" search={search}>
            Set up a run
          </Link>
          <Link to="/sweeps/new" search={search}>
            Set up a sweep
          </Link>
        </div>
      )}
      <h3>Version {shown}</h3>
    </>
  )
}

function Shown({ detail, shown }: { detail: StrategyFull; shown: number }) {
  const stored = useStoredVersion(detail.id, shown)
  const access = useStrategyAccess(detail.id)
  const owner = access === 'owner'
  return (
    <>
      <Heading detail={detail} shown={shown} owner={owner} />
      {access === 'admin' && <p className={styles.note}>Opened as the admin, read-only: this is another user's strategy</p>}
      {stored.isPending && <p className={styles.note}>Reading the version…</p>}
      <Refusal error={stored.error} />
      {stored.data && <VersionPanel key={shown} detail={detail} stored={stored.data} canEdit={owner} />}
      {owner && <GiveCopy key={`copy ${shown}`} detail={detail} version={shown} />}
      <HoldoutPanel key={`holdout ${shown}`} detail={detail} version={shown} canChange={owner} />
      {owner && <KeepOrDelete detail={detail} />}
    </>
  )
}

export function StrategyPage() {
  const { id = '', version } = useParams({ strict: false })
  const detail = useStrategyDetail(id)
  return (
    <section className={styles.page} aria-label="Strategy">
      {detail.isPending && <p className={styles.note}>Reading the strategy…</p>}
      <Refusal error={detail.error} />
      {detail.data && <Shown detail={detail.data} shown={version === undefined ? detail.data.latest_version : Number(version)} />}
    </section>
  )
}
