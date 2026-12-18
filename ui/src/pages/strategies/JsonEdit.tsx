import { useNavigate } from '@tanstack/react-router'
import { useId } from 'react'
import { useAddVersion, useValidate } from '../../api/queries/strategies'
import type { StrategyFull } from '../../api/types/strategies'
import { Refusal, Valid } from '../../builder/DocumentParts'
import styles from '../../styles/builder.module.css'
import layout from '../../styles/builderLayout.module.css'

type Parsed = { spec: unknown } | { problem: string }

function parsed(text: string): Parsed {
  try {
    return { spec: JSON.parse(text) as unknown }
  } catch (error) {
    return { problem: error instanceof Error ? error.message : String(error) }
  }
}

interface JsonEditProps {
  detail: StrategyFull
  text: string
  onText: (text: string) => void
  onDone: () => void
}

export function JsonEdit({ detail, text, onText, onDone }: JsonEditProps) {
  const validate = useValidate()
  const save = useAddVersion(detail.id)
  const navigate = useNavigate()
  const title = useId()
  const read = parsed(text)
  const next = detail.latest_version + 1
  const edit = (value: string) => {
    validate.reset()
    save.reset()
    onText(value)
  }
  const saved = ({ version }: { version: number }) => {
    onDone()
    void navigate({ to: '/strategies/$id/v/$version', params: { id: detail.id, version: String(version) } })
  }
  const spec = 'spec' in read ? read.spec : undefined
  return (
    <section className={layout.definition} aria-labelledby={title}>
      <h3 id={title}>Version {next}, written as JSON</h3>
      <p className={styles.note}>The form cannot show all of this version, so its next version is written here by hand. Validate asks the server; the saved versions stay as they are.</p>
      <label className={layout.jsonEdit}>
        The document to save
        <textarea value={text} spellCheck={false} aria-invalid={'problem' in read ? true : undefined} onChange={(event) => edit(event.target.value)} />
      </label>
      {'problem' in read && <p className={styles.problem}>This is not JSON: {read.problem}</p>}
      <div className={styles.actions}>
        <button type="button" disabled={spec === undefined || validate.isPending} onClick={() => validate.mutate(spec)}>
          Validate
        </button>
        <button type="button" data-variant="primary" disabled={spec === undefined || save.isPending} onClick={() => save.mutate(spec, { onSuccess: saved })}>
          Save as version {next}
        </button>
        <button type="button" onClick={onDone}>
          Discard the draft
        </button>
      </div>
      <Refusal error={save.error ?? validate.error} />
      {validate.data && <Valid validated={validate.data} />}
    </section>
  )
}
