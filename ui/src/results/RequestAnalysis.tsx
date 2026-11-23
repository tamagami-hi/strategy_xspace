import { Link } from '@tanstack/react-router'
import { useState } from 'react'
import { useRequestAnalysis } from '../api/queries/analyses'
import type { NewAnalysis } from '../api/types/analyses'
import { Choose, Text } from '../builder/fields'
import { Problems } from '../pages/admin/Problems'
import styles from '../styles/results.module.css'
import { requestedText } from './analysisStatus'

const SUITE_KINDS = [
  ['full', 'full'],
  ['validation', 'validation'],
] as const
const RUN_KINDS = [
  ...SUITE_KINDS,
  ['monte_carlo', 'monte_carlo'],
  ['regimes', 'regimes'],
  ['attribution', 'attribution'],
  ['smile', 'smile'],
  ['margin', 'margin'],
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

interface Request {
  subject: Pick<NewAnalysis, 'subject_kind' | 'subject_ids' | 'adjustment_id'>
  kinds: readonly (readonly [string, string])[]
  legend: string
  action: string
  note: string
}

function RequestForm({ subject, kinds, legend, action, note }: Request) {
  const [kind, setKind] = useState('full')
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
    request.mutate({ ...subject, kind, parameters: read, ...(asked === '' ? {} : { seed: asked }) })
  }
  return (
    <fieldset className={styles.panel}>
      <legend>{legend}</legend>
      <div className={styles.controls}>
        <Choose label="Kind" value={kind} options={kinds} onChange={setKind} />
        <Text label="Seed" value={seed} onChange={setSeed} />
        <Text label="Parameters, as JSON" value={parameters} onChange={setParameters} />
        <button type="button" disabled={request.isPending} onClick={submit}>
          {action}
        </button>
      </div>
      <p className={styles.note}>{note}</p>
      {typed && (
        <p role="alert" className={styles.problem}>
          {typed}
        </p>
      )}
      {request.data && (
        <p className={styles.note}>
          <span>{requestedText(request.data.starts_after_ts)}</span>{' '}
          <Link to="/analyses/$id" params={{ id: request.data.analysis_id }}>
            Open it
          </Link>
        </p>
      )}
      <Problems error={request.error} />
    </fieldset>
  )
}

export function RequestAnalysis({ run, adjustment }: { run: string; adjustment: string | null }) {
  return (
    <RequestForm
      subject={{ subject_kind: 'run', subject_ids: [run], ...(adjustment === null ? {} : { adjustment_id: adjustment }) }}
      kinds={RUN_KINDS}
      legend="Another analysis"
      action="Request the analysis"
      note="An empty seed is derived from the run and stored; an empty parameters field asks for none. Attribution reads the market again, after the close, and needs the admin's risk-free rate for each day it holds an option. The smile reads each kept day of the chain again, so it takes longer and waits for the close. Margin reads the SPAN files stored for each day a position was open, and gives exchange margin, latest published parameters, no broker add-ons."
    />
  )
}

export function AnalyseSweepAgain({ sweep }: { sweep: string }) {
  return (
    <RequestForm
      subject={{ subject_kind: 'sweep', subject_ids: [sweep] }}
      kinds={SUITE_KINDS}
      legend="Analyse again"
      action="Analyse again"
      note="An empty seed is derived from the sweep and stored; an empty parameters field asks for none. It replaces the sweep's earlier outputs."
    />
  )
}
