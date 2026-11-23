import { Link } from '@tanstack/react-router'
import { useRemoval } from '../../api/queries/removal'
import { ACTIVE } from '../../api/queries/runs'
import type { Sweep } from '../../api/types/sweeps'
import { RemoveDialog } from '../../components/RemoveDialog'
import { counted } from '../../format/counts'
import { sweepName } from './sweepName'

export function RemoveSweep({
  sweep,
  onClose,
  onRemoved,
}: {
  sweep: Sweep
  onClose: () => void
  onRemoved: () => unknown
}) {
  const removal = useRemoval('sweeps', sweep.id, onRemoved)
  const going = ACTIVE.includes(sweep.status)
  return (
    <RemoveDialog
      question={`Remove the sweep “${sweepName(sweep)}”?`}
      action="Remove the sweep"
      gone="Nothing was removed: this sweep is already gone."
      removal={removal}
      allowed={!going}
      onConfirm={() => removal.mutate('')}
      onClose={onClose}
    >
      {going ? (
        <p>
          A sweep that has not ended cannot be removed: cancel it first on <Link to="/jobs">the jobs page</Link>.
        </p>
      ) : (
        <p>
          Its {counted(sweep.trials_total, 'trials')}, their results and its analyses go with it. The trials stay
          counted.
        </p>
      )}
    </RemoveDialog>
  )
}
