import { useNavigate } from '@tanstack/react-router'
import { useId, useMemo } from 'react'
import { useAddVersion, useStoredVersion, useValidate } from '../../api/queries/strategies'
import type { StoredVersion, StrategyFull } from '../../api/types/strategies'
import { Builder, PlainWords, Summary } from '../../builder/Builder'
import { JsonPreview, Refusal, Valid, Verdict, refusals } from '../../builder/DocumentParts'
import { type Draft, toDocument } from '../../builder/draft'
import { readDocument } from '../../builder/fromDocument'
import styles from '../../styles/builder.module.css'
import layout from '../../styles/builderLayout.module.css'
import { ReadAgain } from '../../components/ReadAgain'
import { useKept } from '../shell/kept'
import { JsonEdit } from './JsonEdit'

interface Props {
  detail: StrategyFull
  stored: StoredVersion
  shown: number
  canEdit: boolean
}

interface ReadProps extends Props {
  onEdit: (draft: Draft) => void
  onJson: (text: string) => void
  validate: ReturnType<typeof useValidate>
}

function Read({ detail, stored, shown, canEdit, onEdit, onJson, validate }: ReadProps) {
  const read = useMemo(() => readDocument(stored.spec), [stored.spec])
  const whole = read.unread.length === 0
  const title = useId()
  return (
    <section className={layout.definition} aria-labelledby={title}>
      <h3 id={title}>Version {shown}</h3>
      {whole ? (
        <PlainWords draft={read.draft} />
      ) : (
        <p className={styles.problem}>This version holds what the form cannot show, so it opens as JSON: {read.unread.join(', ')}</p>
      )}
      <div className={styles.actions}>
        <button type="button" onClick={() => validate.mutate(stored.spec)} disabled={validate.isPending}>
          Validate
        </button>
        {canEdit && whole && (
          <button type="button" data-variant="primary" onClick={() => onEdit(read.draft)}>
            Edit as version {detail.latest_version + 1}
          </button>
        )}
        {canEdit && !whole && (
          <button type="button" data-variant="primary" onClick={() => onJson(JSON.stringify(stored.spec, null, 2))}>
            Edit as JSON
          </button>
        )}
      </div>
      <Refusal error={validate.error} />
      {validate.data && <Valid validated={validate.data} />}
      <JsonPreview spec={stored.spec} open />
    </section>
  )
}

function Definition(props: Props) {
  const { detail, shown } = props
  const [draft, setDraft] = useKept<Draft | null>(`strategy:${detail.id}:v${shown}:draft`, null)
  const [json, setJson] = useKept<string | null>(`strategy:${detail.id}:v${shown}:json`, null)
  const validate = useValidate()
  const save = useAddVersion(detail.id)
  const navigate = useNavigate()
  const failed = save.error ?? validate.error
  const issues = useMemo(() => [...refusals(failed), ...(validate.data?.warnings ?? [])], [failed, validate.data])
  if (json !== null) {
    return <JsonEdit detail={detail} text={json} onText={setJson} onDone={() => setJson(null)} />
  }
  if (draft === null) {
    return <Read {...props} onEdit={setDraft} onJson={setJson} validate={validate} />
  }
  const update = (patch: Partial<Draft>) => {
    validate.reset()
    setDraft((current) => (current ? { ...current, ...patch } : current))
  }
  const spec = toDocument(draft)
  const saved = ({ version }: { version: number }) => {
    setDraft(null)
    void navigate({ to: '/strategies/$id/v/$version', params: { id: detail.id, version: String(version) } })
  }
  const actions = (
    <>
      <button type="button" onClick={() => validate.mutate(spec)} disabled={validate.isPending}>
        Validate
      </button>
      <button type="button" data-variant="primary" disabled={save.isPending} onClick={() => save.mutate(spec, { onSuccess: saved })}>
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
  )
  return (
    <Builder
      draft={draft}
      update={update}
      issues={issues}
      summary={
        <Summary draft={draft} verdict={<Verdict failed={failed} validated={validate.data} checking={validate.isPending} />} actions={actions} />
      }
      below={<JsonPreview spec={spec} />}
    />
  )
}

export function DefinitionTab({ detail, shown, canEdit }: { detail: StrategyFull; shown: number; canEdit: boolean }) {
  const stored = useStoredVersion(detail.id, shown)
  if (stored.isPending) {
    return <p className={styles.note}>Reading the version…</p>
  }
  if (stored.data === undefined) {
    return <Refusal error={stored.error} />
  }
  return (
    <>
      <ReadAgain what="The version" query={stored} />
      <Definition key={shown} detail={detail} stored={stored.data} shown={shown} canEdit={canEdit} />
    </>
  )
}
