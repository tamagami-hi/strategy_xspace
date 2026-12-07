import { marketKey, useSend } from '../../api/queries/admin'
import type { JobEnded, RebuildCheck, RegistryState as Registry } from '../../api/types/admin'
import { countText, counted } from '../../format/counts'
import { istDateTime } from '../../format/time'
import styles from '../../styles/admin.module.css'
import { useConfirm } from './Confirm'
import { Problems } from './Problems'

function LastCheck({ check }: { check: JobEnded | null }) {
  if (check === null) {
    return <p>No check has run yet</p>
  }
  if (check.status === 'failed') {
    return (
      <p role="alert" className={styles.problem}>
        The last registry check failed: {check.error}
      </p>
    )
  }
  return (
    <p>
      Last check {istDateTime(check.finished_ts)}: {check.status}
    </p>
  )
}

function LastRebuild({ rebuild }: { rebuild: RebuildCheck | null }) {
  if (rebuild === null) {
    return <p>No rebuild check has run yet</p>
  }
  if (!rebuild.reproduced) {
    return (
      <p role="alert" className={styles.problem}>
        The last rebuild check did not reproduce the registry: {rebuild.difference}
      </p>
    )
  }
  const withdrawn = rebuild.withdrawn ?? 0
  return (
    <p>
      Last rebuild check {istDateTime(rebuild.finished_ts)}: reproduced {counted(rebuild.keys, 'keys')} over{' '}
      {counted(rebuild.source_days, 'source-days')}
      {withdrawn > 0 && `, ${countText(withdrawn)} taken as withdrawn`}
    </p>
  )
}

export function RegistryState({ registry }: { registry: Registry | null }) {
  const { ask, question } = useConfirm()
  const check = useSend<undefined, { job_id: string }>(
    'POST',
    () => '/api/v1/admin/market/registry-check',
    () => undefined,
    [marketKey],
  )
  function start() {
    ask('Queue a registry check with the rebuild check. It is held while the session is open.', () =>
      check.mutate(undefined),
    )
  }
  return (
    <fieldset className={styles.panel}>
      <legend>Registry</legend>
      {registry === null ? (
        <p>No archive is configured</p>
      ) : (
        <>
          <p>{counted(registry.ids, 'ids')}</p>
          <LastCheck check={registry.last_check} />
          <LastRebuild rebuild={registry.last_rebuild} />
        </>
      )}
      <div className={styles.tools}>
        <button type="button" disabled={registry === null || check.isPending} onClick={start}>
          Queue a registry check
        </button>
        {registry === null && <p className={styles.note}>A check needs the archive.</p>}
      </div>
      <Problems error={check.error} />
      {check.isSuccess && <p role="status">The registry check is queued; it waits if the session is open</p>}
      {question}
    </fieldset>
  )
}
