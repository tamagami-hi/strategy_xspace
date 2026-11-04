import { Link } from '@tanstack/react-router'
import { useState } from 'react'
import { useRequestAnalysis } from '../api/queries/analyses'
import type { NewAnalysis } from '../api/types/analyses'
import { Choose, Text } from '../builder/fields'
import { Problems } from '../pages/admin/Problems'
import styles from '../styles/results.module.css'
import { queuedText } from './AnalysisView'

const KINDS = [
  ['full', 'full'],
  ['validation', 'validation'],
  ['monte_carlo', 'monte_carlo'],
  ['regimes', 'regimes'],
] as const

const WHOLE = /^\d+$/
const MAX_SEED = 2n ** 64n - 1n

function isSeed(text: string) {
  return WHOLE.test(text) && BigInt(text) <= MAX_SEED
}

function parametersOf(text: string): Record<string, unknown> | null {
  if (text.trim() === '') {
    return {}
  }
  try {
    const read: unknown = JSON.parse(text)
    return typeof read === 'object' && read !== null && !Array.isArray(read) ? (read as Record<string, unknown>) : null
  } catch {
    return null
  }
}

export function RequestAnalysis({ run, adjustment }: { run: string; adjustment: string | null }) {
  const [kind, setKind] = useState<(typeof KINDS)[number][0]>('full')
  const [seed, setSeed] = useState('')
  const [parameters, setParameters] = useState('')
  const [typed, setTyped] = useState<string | null>(null)
  const request = useRequestAnalysis()
  function submit() {
    const read = parametersOf(parameters)
    const asked = seed.trim()
    if (asked !== '' && !isSeed(asked)) {
      setTyped('Type the seed as a whole number below 2^64')
      return
    }
    if (read === null) {
      setTyped('Type the parameters as a JSON object')
      return
    }
    setTyped(null)
    const analysis: NewAnalysis = {
      subject_kind: 'run',
      subject_ids: [run],
      kind,
      parameters: read,
      ...(adjustment === null ? {} : { adjustment_id: adjustment }),
      ...(asked === '' ? {} : { seed: asked }),
    }
    request.mutate(analysis)
  }
  return (
    <fieldset className={styles.panel}>
      <legend>Another analysis</legend>
      <div className={styles.controls}>
        <Choose label="Kind" value={kind} options={KINDS} onChange={setKind} />
        <Text label="Seed" value={seed} onChange={setSeed} />
        <Text label="Parameters, as JSON" value={parameters} onChange={setParameters} />
        <button type="button" disabled={request.isPending} onClick={submit}>
          Request the analysis
        </button>
      </div>
      <p className={styles.note}>An empty seed is derived from the run and stored; an empty parameters field asks for none.</p>
      {typed && (
        <p role="alert" className={styles.problem}>
          {typed}
        </p>
      )}
      {request.data && (
        <p className={styles.note}>
          <span>{queuedText(request.data.starts_after_ts)}</span>{' '}
          <Link to="/analyses/$id" params={{ id: request.data.analysis_id }}>
            Open it
          </Link>
        </p>
      )}
      <Problems error={request.error} />
    </fieldset>
  )
}
