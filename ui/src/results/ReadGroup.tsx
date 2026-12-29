import type { ReactNode } from 'react'
import { useAnalysis, useRequestAnalysis } from '../api/queries/analyses'
import type { RunAnalysis } from '../api/types'
import { ReadFailure } from '../components/ReadFailure'
import { Problems } from '../pages/admin/Problems'
import styles from '../styles/results.module.css'
import { endedText, requestedText, unfinishedText } from './analysisStatus'
import { trialNotAnalysed } from './trialNotes'

const DONE = 'done'

export interface ReadView {
  run: string
  adjustment: string | null
  canRequest: boolean
  starts: number | null
  trial: boolean
}

export interface Read {
  view: ReadView
  kind: string
  what: string
  shown: (id: string) => ReactNode
}

export function WorkItOut({ read, text }: { read: Read; text: string }) {
  const request = useRequestAnalysis()
  const { view } = read
  const ask = () =>
    request.mutate({
      subject_kind: 'run',
      subject_ids: [view.run],
      kind: read.kind,
      parameters: {},
      ...(view.adjustment === null ? {} : { adjustment_id: view.adjustment }),
    })
  if (request.data) {
    return <p className={styles.note}>{requestedText(request.data.starts_after_ts)}</p>
  }
  return (
    <>
      <p className={styles.note}>{text}</p>
      {view.canRequest && (
        <div>
          <button type="button" disabled={request.isPending} onClick={ask}>
            Work out the {read.what}
          </button>
        </div>
      )}
      <Problems error={request.error} />
    </>
  )
}

function Followed({ read, row }: { read: Read; row: RunAnalysis }) {
  const analysis = useAnalysis(row.analysis_id)
  const detail = analysis.data
  const status = detail?.status ?? (analysis.error ? null : row.status)
  const unfinished = unfinishedText(status, detail?.starts_after_ts ?? read.view.starts)
  if (unfinished !== null) {
    return (
      <p className={styles.note}>
        Working out the {read.what}: {unfinished}
      </p>
    )
  }
  const ended = endedText(status, detail?.summary)
  if (ended !== null) {
    return <WorkItOut read={read} text={ended} />
  }
  if (analysis.error) {
    return <ReadFailure what={`The ${read.what}`} query={analysis} />
  }
  if (detail === undefined) {
    return <p className={styles.note}>Reading the {read.what}…</p>
  }
  return read.shown(row.analysis_id)
}

export function ReadBody({ read, row }: { read: Read; row: RunAnalysis | null }) {
  if (row === null) {
    const none = read.view.trial
      ? trialNotAnalysed(read.what, read.view.canRequest)
      : `No ${read.what} has been worked out for this view.`
    return <WorkItOut read={read} text={none} />
  }
  if (row.status === DONE) {
    return read.shown(row.analysis_id)
  }
  return <Followed read={read} row={row} />
}
