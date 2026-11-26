import { useNavigate } from '@tanstack/react-router'
import { useMemo } from 'react'
import { useCreateStrategy, useValidate } from '../../api/queries/strategies'
import { Builder, Summary } from '../../builder/Builder'
import { JsonPreview, Verdict, refusals } from '../../builder/DocumentParts'
import { type Draft, blank, toDocument } from '../../builder/draft'
import { missingBasics } from '../../builder/missing'
import styles from '../../styles/builder.module.css'
import { useKept } from '../shell/kept'
import { PageHeader } from '../shell/PageHeader'

export function StrategyEditorPage() {
  const [draft, setDraft] = useKept<Draft>('strategy:new:draft', blank)
  const validate = useValidate()
  const create = useCreateStrategy()
  const navigate = useNavigate()
  const update = (patch: Partial<Draft>) => {
    validate.reset()
    create.reset()
    setDraft((current) => ({ ...current, ...patch }))
  }
  const spec = toDocument(draft)
  const missing = missingBasics(draft)
  const failed = create.error ?? validate.error
  const issues = useMemo(() => [...refusals(failed), ...(validate.data?.warnings ?? [])], [failed, validate.data])
  const save = () =>
    create.mutate(
      { name: draft.name, description: draft.description, spec },
      {
        onSuccess: (made) => {
          setDraft(blank())
          void navigate({ to: '/runs/new', search: { strategy: made.id, version: made.version } })
        },
      },
    )
  const actions = (
    <>
      <button type="button" onClick={() => validate.mutate(spec)} disabled={validate.isPending || missing !== null}>
        Validate
      </button>
      <button type="button" data-variant="primary" onClick={save} disabled={create.isPending || missing !== null}>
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
            verdict={<Verdict failed={failed} validated={validate.data} checking={validate.isPending} missing={missing} />}
            actions={actions}
          />
        }
        below={<JsonPreview spec={spec} />}
      />
    </section>
  )
}
