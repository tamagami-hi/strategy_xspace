import { useState } from 'react'
import { ApiError } from '../api/client'
import type { Problem, Validated } from '../api/types'
import styles from '../styles/builder.module.css'
import layout from '../styles/builderLayout.module.css'

export function refusals(error: Error | null): Problem[] {
  return error instanceof ApiError ? error.details : []
}

export function Refusal({ error }: { error: Error | null }) {
  if (!error) {
    return null
  }
  const worded = refusals(error).filter((issue) => (issue.message ?? issue.problem) !== undefined)
  return (
    <div role="alert" className={styles.problem}>
      <p>{error.message}</p>
      <ul>
        {worded.map((issue, index) => (
          <li key={index}>
            {issue.path === undefined ? '' : `${issue.path}: `}
            {issue.message ?? issue.problem}
          </li>
        ))}
      </ul>
    </div>
  )
}

export function Valid({ validated }: { validated: Validated }) {
  return (
    <div role="status">
      <p>The document is valid.</p>
      <ul>
        {validated.warnings.map((warning, index) => (
          <li key={index}>
            {warning.code}: {warning.message}
          </li>
        ))}
      </ul>
    </div>
  )
}

export function Verdict({
  failed,
  validated,
  checking,
  missing = null,
}: {
  failed: Error | null
  validated: Validated | undefined
  checking: boolean
  missing?: string | null
}) {
  if (failed) {
    return <Refusal error={failed} />
  }
  if (validated) {
    return <Valid validated={validated} />
  }
  if (missing !== null) {
    return <p className={styles.note}>{missing}</p>
  }
  return <p className={styles.note}>{checking ? 'Asking the server…' : 'Not checked since the last change: Validate asks the server.'}</p>
}

type Copying = 'idle' | 'copied' | 'refused'

export function JsonPreview({ spec, open = false }: { spec: unknown; open?: boolean }) {
  const [copying, setCopying] = useState<Copying>('idle')
  const json = JSON.stringify(spec, null, 2)
  const copy = () =>
    Promise.resolve()
      .then(() => navigator.clipboard.writeText(json))
      .then(
        () => setCopying('copied'),
        () => setCopying('refused'),
      )
  return (
    <details className={layout.preview} open={open}>
      <summary>The document</summary>
      <div className={styles.row}>
        <button type="button" onClick={copy}>
          Copy the JSON
        </button>
        {copying === 'copied' && <span className={styles.note}>Copied.</span>}
        {copying === 'refused' && <span className={styles.problem}>The browser refused: select the text instead.</span>}
      </div>
      <pre aria-label="The document as JSON">{json}</pre>
    </details>
  )
}
