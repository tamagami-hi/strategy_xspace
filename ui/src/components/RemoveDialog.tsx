import type { ReactNode } from 'react'
import { ApiError } from '../api/client'
import { isGone } from '../api/gone'
import type { Problem } from '../api/types'
import styles from '../styles/overlays.module.css'
import { Dialog } from './Dialog'

function plainDetail({ kind, name, path, problem, message }: Problem) {
  return name === undefined ? `${path}: ${problem ?? message}` : `${kind} ${name}: ${problem}`
}

function Refusal({
  error,
  gone,
  detailText,
  note,
}: {
  error: Error
  gone: string
  detailText: (detail: Problem) => ReactNode
  note?: (details: Problem[]) => ReactNode
}) {
  if (isGone(error)) {
    return (
      <p role="alert" className={styles.refused}>
        {gone}
      </p>
    )
  }
  const details = error instanceof ApiError ? error.details : []
  return (
    <div role="alert" className={styles.refused}>
      <p>{error.message}</p>
      {details.length > 0 && (
        <ul>
          {details.map((detail, index) => (
            <li key={index}>{detailText(detail)}</li>
          ))}
        </ul>
      )}
      {note?.(details)}
    </div>
  )
}

export interface RemoveDialogProps {
  question: string
  action: string
  gone: string
  removal: { isPending: boolean; error: Error | null }
  allowed?: boolean
  detailText?: (detail: Problem) => ReactNode
  note?: (details: Problem[]) => ReactNode
  onConfirm: () => void
  onClose: () => void
  children: ReactNode
}

export function RemoveDialog({
  question,
  action,
  gone,
  removal: { isPending: busy, error },
  allowed = true,
  detailText = plainDetail,
  note,
  onConfirm,
  onClose,
  children,
}: RemoveDialogProps) {
  const unlessBusy = (act: () => void) => (busy ? undefined : act())
  return (
    <Dialog
      alert
      title={question}
      open
      onClose={() => unlessBusy(onClose)}
      actions={
        <>
          <button type="button" data-autofocus aria-disabled={busy || undefined} onClick={() => unlessBusy(onClose)}>
            Cancel
          </button>
          {allowed && (
            <button
              type="button"
              data-variant="danger"
              aria-disabled={busy || undefined}
              onClick={() => unlessBusy(onConfirm)}
            >
              {busy ? 'Removing…' : action}
            </button>
          )}
        </>
      }
    >
      {children}
      {allowed && <p>This cannot be undone.</p>}
      {error && <Refusal error={error} gone={gone} detailText={detailText} note={note} />}
    </Dialog>
  )
}
