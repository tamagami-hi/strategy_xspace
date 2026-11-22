import { useNavigate } from '@tanstack/react-router'
import { useMemo, useState } from 'react'
import { useCreateStrategy, useValidate } from '../../api/queries/strategies'
import { Builder, Summary } from '../../builder/Builder'
import { JsonPreview, Verdict, refusals } from '../../builder/DocumentParts'
import { type Draft, straddle, toDocument } from '../../builder/draft'
import styles from '../../styles/builder.module.css'
import { PageHeader } from '../shell/PageHeader'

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
  const save = () =>
    create.mutate(
      { name: draft.name, description: draft.description, spec },
      { onSuccess: (made) => navigate({ to: '/runs/new', search: { strategy: made.id, version: made.version } }) },
    )
  const actions = (
    <>
      <button type="button" onClick={() => validate.mutate(spec)} disabled={validate.isPending}>
        Validate
      </button>
      <button type="button" data-variant="primary" onClick={save} disabled={create.isPending}>
        Save as version 1
      </button>
    </>
  )
  return (
    <section className={styles.page} aria-label="The strategy builder">
      <PageHeader title="New strategy" meta="Saved as version 1, then set up its run" />
      <Builder
        draft={draft}
        update={update}
        issues={issues}
        summary={
          <Summary
            draft={draft}
            verdict={<Verdict failed={failed} validated={validate.data} checking={validate.isPending} />}
            actions={actions}
          />
        }
        below={<JsonPreview spec={spec} />}
      />
    </section>
  )
}
