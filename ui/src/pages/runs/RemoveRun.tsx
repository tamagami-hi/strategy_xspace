import { Link } from '@tanstack/react-router'
import { useRemoval } from '../../api/queries/removal'
import { useShares } from '../../api/queries/results'
import { ACTIVE } from '../../api/queries/runs'
import type { RunDetail } from '../../api/types'
import { RemoveDialog } from '../../components/RemoveDialog'

const GOES = 'Its results, adjustments and analyses go with it, and any comparison of it. Its trials stay counted.'

export function RemoveRun({
  run,
  onClose,
  onRemoved,
}: {
  run: Pick<RunDetail, 'id' | 'name' | 'status'>
  onClose: () => void
  onRemoved: () => unknown
}) {
  const removal = useRemoval('runs', run.id, onRemoved)
  const going = ACTIVE.includes(run.status)
  const shares = useShares(run.id, !going)
  const readers = shares.data?.items.map((share) => share.grantee.username) ?? []
  return (
    <RemoveDialog
      question={`Remove the run “${run.name}”?`}
      action="Remove the run"
      gone="Nothing was removed: a sweep's trial goes with its sweep, or this run is already gone."
      removal={removal}
      allowed={!going}
      onConfirm={() => removal.mutate('')}
      onClose={onClose}
    >
      {going ? (
        <p>
          A run that has not ended cannot be removed: cancel it first on <Link to="/jobs">the jobs page</Link>.
        </p>
      ) : (
        <p>{readers.length === 0 ? GOES : `${GOES} ${readers.join(', ')} will no longer read it.`}</p>
      )}
    </RemoveDialog>
  )
}
