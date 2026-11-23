import { Link } from '@tanstack/react-router'
import { useId, useState } from 'react'
import { useRemoval } from '../../api/queries/removal'
import type { Problem } from '../../api/types'
import { RemoveDialog } from '../../components/RemoveDialog'
import { counted } from '../../format/counts'
import styles from '../../styles/overlays.module.css'

export interface StrategyCounts {
  versions: number
  runs?: number
  sweeps?: number
}

const HOLDOUT_SPEND = /hold-out spend/
const WITH_RESULTS =
  'Every run and sweep of it, with their results, adjustments, analyses and shares. Its trials stay counted.'
const ALONE = 'Its versions go with it. It goes alone only while no run, sweep, trial or hold-out cites it.'
const NOTHING = 'Nothing was removed.'
const SPENT = `${NOTHING} A hold-out is spent once and its run stays for good, so this strategy cannot be removed: archive it, and it leaves the lists with its results kept.`

function some(count: number | undefined, units: string) {
  return count === undefined ? [] : [count === 0 ? `no ${units.slice(0, -1)}` : counted(count, units)]
}

function listed(parts: string[]) {
  return parts.length < 2 ? parts.join('') : `${parts.slice(0, -1).join(', ')} and ${parts[parts.length - 1]}`
}

function citedBy({ runs = 0, sweeps = 0 }: StrategyCounts) {
  const parts = [
    ...(runs > 0 ? [counted(runs, 'runs')] : []),
    ...(sweeps > 0 ? [counted(sweeps, 'sweeps')] : []),
  ]
  const verb = runs + sweeps === 1 ? 'cites' : 'cite'
  return parts.length === 0 ? null : `${listed(parts)} ${verb} it, so it cannot go alone.`
}

function detailText({ kind, id, name, problem }: Problem) {
  if (id === undefined || name === undefined) {
    return problem
  }
  return (
    <>
      {kind}{' '}
      {kind === 'sweep' ? (
        <Link to="/sweeps/$id" params={{ id }}>
          {name}
        </Link>
      ) : (
        <Link to="/runs/$id" params={{ id }}>
          {name}
        </Link>
      )}
      : {problem}
    </>
  )
}

function noteOf(details: Problem[]) {
  const spent = details.some(({ problem }) => problem !== undefined && HOLDOUT_SPEND.test(problem))
  return <p className={styles.refusedNote}>{spent ? SPENT : NOTHING}</p>
}

function Choice({
  label,
  about,
  chosen,
  disabled = false,
  onChoose,
}: {
  label: string
  about: string
  chosen: boolean
  disabled?: boolean
  onChoose: () => void
}) {
  const id = useId()
  return (
    <div className={styles.choice}>
      <input
        type="radio"
        id={id}
        name="what-goes"
        aria-describedby={`${id}-about`}
        checked={chosen}
        disabled={disabled}
        onChange={onChoose}
      />
      <label htmlFor={id}>{label}</label>
      <p id={`${id}-about`}>{about}</p>
    </div>
  )
}

export function RemoveStrategy({
  id,
  name,
  counts,
  onClose,
  onRemoved,
}: {
  id: string
  name: string
  counts: StrategyCounts
  onClose: () => void
  onRemoved: () => unknown
}) {
  const removal = useRemoval('strategies', id, onRemoved)
  const cited = citedBy(counts)
  const [withResults, setWithResults] = useState(cited !== null)
  const choose = (chosen: boolean) => {
    removal.reset()
    setWithResults(chosen)
  }
  const what = withResults ? 'the strategy and its results' : 'the strategy'
  const has = [counted(counts.versions, 'versions'), ...some(counts.runs, 'runs'), ...some(counts.sweeps, 'sweeps')]
  return (
    <RemoveDialog
      question={withResults ? `Remove the strategy “${name}” and its results?` : `Remove the strategy “${name}”?`}
      action={`Remove ${what}`}
      gone="Nothing was removed: this strategy is already gone."
      removal={removal}
      detailText={detailText}
      note={withResults ? noteOf : undefined}
      onConfirm={() => removal.mutate(withResults ? '?results=true' : '')}
      onClose={onClose}
    >
      <p>It has {listed(has)}.</p>
      <fieldset className={styles.choices}>
        <legend>What goes</legend>
        <Choice
          label="The strategy alone"
          about={cited ?? ALONE}
          chosen={!withResults}
          disabled={cited !== null}
          onChoose={() => choose(false)}
        />
        <Choice
          label="The strategy and its results"
          about={WITH_RESULTS}
          chosen={withResults}
          onChoose={() => choose(true)}
        />
      </fieldset>
    </RemoveDialog>
  )
}
