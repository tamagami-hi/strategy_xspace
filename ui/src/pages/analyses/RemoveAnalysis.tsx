import { useRemoval } from '../../api/queries/removal'
import type { AnalysisDetail } from '../../api/types/analyses'
import { RemoveDialog } from '../../components/RemoveDialog'
import { kindTitle } from './kindNames'

const RUNNING = ['claimed', 'running']
const RUNNING_REASON = 'the analysis is running: wait for it'
const STAYS: Record<AnalysisDetail['subject_kind'], string> = {
  run: 'The run and its results stay.',
  sweep: 'The sweep and its results stay.',
  compare: 'Both runs and their results stay.',
}

type Removed = Pick<AnalysisDetail, 'id' | 'kind' | 'status' | 'subject_kind'>

export function whyKept({ status }: Pick<Removed, 'status'>): string | undefined {
  return RUNNING.includes(status) ? RUNNING_REASON : undefined
}

export function RemoveAnalysis({
  analysis,
  of,
  onClose,
  onRemoved,
}: {
  analysis: Removed
  of: string
  onClose: () => void
  onRemoved: () => unknown
}) {
  const removal = useRemoval('analyses', analysis.id, onRemoved)
  const goes =
    analysis.status === 'queued'
      ? 'It has not started: its job is cancelled.'
      : 'Its report, figures and tables go with it.'
  return (
    <RemoveDialog
      question={`Remove the analysis “${kindTitle(analysis.kind)}” of ${of}?`}
      action="Remove the analysis"
      gone="Nothing was removed: this analysis is already gone."
      removal={removal}
      onConfirm={() => removal.mutate('')}
      onClose={onClose}
    >
      <p>
        {goes} {STAYS[analysis.subject_kind]}
      </p>
    </RemoveDialog>
  )
}
