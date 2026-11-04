import { useNavigate } from '@tanstack/react-router'
import { useMemo, useState } from 'react'
import { useAddVersion, useValidate } from '../../api/queries/strategies'
import type { StoredVersion, StrategyFull } from '../../api/types/strategies'
import { BuilderForm } from '../../builder/BuilderForm'
import { JsonPreview, Refusal, Valid, refusals } from '../../builder/DocumentParts'
import { type Draft, toDocument } from '../../builder/draft'
import { readDocument } from '../../builder/fromDocument'
import styles from '../../styles/builder.module.css'

export function VersionPanel({
  detail,
  stored,
  canEdit,
}: {
  detail: StrategyFull
  stored: StoredVersion
  canEdit: boolean
}) {
  const read = useMemo(() => readDocument(stored.spec), [stored.spec])
  const [draft, setDraft] = useState<Draft | null>(null)
  const validate = useValidate()
  const save = useAddVersion(detail.id)
  const navigate = useNavigate()
  const update = (patch: Partial<Draft>) => {
    validate.reset()
    setDraft((current) => (current ? { ...current, ...patch } : current))
  }
  const spec = draft ? toDocument(draft) : stored.spec
  const failed = save.error ?? validate.error
  const issues = useMemo(() => [...refusals(failed), ...(validate.data?.warnings ?? [])], [failed, validate.data])
  const whole = read.unread.length === 0
  const saved = ({ version }: { version: number }) =>
    navigate({ to: '/strategies/$id/v/$version', params: { id: detail.id, version: String(version) } })
  return (
    <>
      {whole ? (
        <fieldset className={styles.frozen} disabled={draft === null}>
          <BuilderForm draft={draft ?? read.draft} update={update} issues={issues} />
        </fieldset>
      ) : (
        <p className={styles.problem}>This version holds what the form cannot show, so it opens as JSON: {read.unread.join(', ')}</p>
      )}
      <div className={styles.actions}>
        <button type="button" onClick={() => validate.mutate(spec)} disabled={validate.isPending}>
          Validate
        </button>
        {canEdit && whole && draft === null && (
          <button type="button" onClick={() => setDraft(read.draft)}>
            Edit as version {detail.latest_version + 1}
          </button>
        )}
        {draft !== null && (
          <>
            <button type="button" disabled={save.isPending} onClick={() => save.mutate(spec, { onSuccess: saved })}>
              Save as new version
            </button>
            <button
              type="button"
              onClick={() => {
                validate.reset()
                setDraft(null)
              }}
            >
              Discard the draft
            </button>
          </>
        )}
      </div>
      <Refusal error={failed} />
      {validate.data && !failed && <Valid validated={validate.data} />}
      <JsonPreview spec={spec} open={!whole} />
    </>
  )
}
