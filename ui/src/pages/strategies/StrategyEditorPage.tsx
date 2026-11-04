import { useNavigate } from '@tanstack/react-router'
import { useMemo, useState } from 'react'
import { useCreateStrategy, useValidate } from '../../api/queries/strategies'
import { BuilderForm } from '../../builder/BuilderForm'
import { JsonPreview, Refusal, Valid, refusals } from '../../builder/DocumentParts'
import { type Draft, straddle, toDocument } from '../../builder/draft'
import styles from '../../styles/builder.module.css'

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
  const issues = useMemo(() => [...refusals(failed), ...(validate.data?.warnings ?? [])], [failed, validate.data])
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
      <Refusal error={failed} />
      {validate.data && !failed && <Valid validated={validate.data} />}
      <JsonPreview spec={spec} />
    </section>
  )
}
