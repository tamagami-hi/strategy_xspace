import { Link, useNavigate } from '@tanstack/react-router'
import { ApiError } from '../../api/client'
import { useShares } from '../../api/queries/results'
import { ACTIVE, useDeleteRun } from '../../api/queries/runs'
import type { RunDetail } from '../../api/types'
import styles from '../../styles/results.module.css'
import { Dialog } from '../../components/Dialog'
import { Problems } from '../admin/Problems'

const NOT_FOUND = 404

function questionOf(name: string, sharedWith: string[]) {
  const asked = `Delete ${name} for good? Its results, adjustments and analyses go with it. Its trials stay counted.`
  return sharedWith.length === 0 ? asked : `${asked} ${sharedWith.join(', ')} will no longer read it.`
}

function Refusal({ error }: { error: Error | null }) {
  if (error instanceof ApiError && error.status === NOT_FOUND) {
    return (
      <p role="alert" className={styles.problem}>
        Nothing was deleted: a sweep's trial goes with its sweep, or this run is already gone.
      </p>
    )
  }
  return <Problems error={error} />
}

export function DeleteRun({ detail, open, onClose }: { detail: RunDetail; open: boolean; onClose: () => void }) {
  const remove = useDeleteRun(detail.id)
  const shares = useShares(detail.id, open)
  const navigate = useNavigate()
  const running = ACTIVE.includes(detail.status)
  const sharedWith = shares.data?.items.map((share) => share.grantee.username) ?? []
  return (
    <Dialog
      alert
      title="Delete this run"
      open={open}
      onClose={onClose}
      actions={
        <>
          {!running && (
            <button
              type="button"
              data-variant="danger"
              disabled={remove.isPending}
              onClick={() => remove.mutate(undefined, { onSuccess: () => navigate({ to: '/runs' }) })}
            >
              Yes, delete
            </button>
          )}
          <button type="button" data-autofocus onClick={onClose}>
            Keep it
          </button>
        </>
      }
    >
      {running ? (
        <p>
          A run that has not ended cannot be deleted: cancel it first on <Link to="/jobs">the jobs page</Link>.
        </p>
      ) : (
        <p>{questionOf(detail.name, sharedWith)}</p>
      )}
      <Refusal error={remove.error} />
    </Dialog>
  )
}
