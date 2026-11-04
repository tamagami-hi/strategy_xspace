import { useNavigate } from '@tanstack/react-router'
import { useMemo, useState } from 'react'
import { ApiError } from '../../api/client'
import { useCreateStrategy, useValidate } from '../../api/queries/strategies'
import { BuilderForm } from '../../builder/BuilderForm'
import { type Draft, straddle, toDocument } from '../../builder/draft'
import styles from '../../styles/builder.module.css'

function issuesOf(error: Error | null) {
  return error instanceof ApiError ? error.details : []
}

export function StrategyEditorPage() {
  const [draft, setDraft] = useState<Draft>(straddle)
  const validate = useValidate()
  const create = useCreateStrategy()
  const navigate = useNavigate()
  const update = (patch: Partial<Draft>) => {
    validate.reset()
    setDraft((current) => ({ ...current, ...patch }))
  }
  const spec = toDocument(draft)
  const failed = create.error ?? validate.error
  const refused = issuesOf(failed)
  const issues = useMemo(() => [...refused, ...(validate.data?.warnings ?? [])], [failed, validate.data])
  return (
    <section className={styles.page} aria-label="The strategy builder">
      <h2>New strategy</h2>
      <BuilderForm draft={draft} update={update} issues={issues} />
      <div className={styles.actions}>
        <button type="button" onClick={() => validate.mutate(spec)} disabled={validate.isPending}>
          Validate
        </button>
        <button
          type="button"
          onClick={() =>
            create.mutate(
              { name: draft.name, description: draft.description, spec },
              { onSuccess: (made) => navigate({ to: '/runs/new', search: { strategy: made.id, version: made.version } }) },
            )
          }
          disabled={create.isPending}
        >
          Save as version 1
        </button>
      </div>
      {failed && (
        <div role="alert" className={styles.problem}>
          <p>{failed.message}</p>
          <ul>
            {refused.map((issue, index) => (
              <li key={index}>
                {issue.path === undefined ? '' : `${issue.path}: `}
                {issue.message ?? issue.problem}
              </li>
            ))}
          </ul>
        </div>
      )}
      {validate.data && !failed && (
        <div role="status">
          <p>The document is valid.</p>
          <ul>
            {validate.data.warnings.map((warning, index) => (
              <li key={index}>
                {warning.code}: {warning.message}
              </li>
            ))}
          </ul>
        </div>
      )}
      <details className={styles.preview}>
        <summary>The document</summary>
        <pre aria-label="The document as JSON">{JSON.stringify(spec, null, 2)}</pre>
      </details>
    </section>
  )
}
