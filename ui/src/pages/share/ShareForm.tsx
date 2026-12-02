import { type FormEvent, useState } from 'react'
import { useRunList } from '../../api/queries/runs'
import { type ToEach, givenKey, stillChosen, useSendToEach } from '../../api/queries/sharing'
import { useStrategies } from '../../api/queries/strategies'
import { Choose } from '../../builder/fields'
import { UserPicker } from '../../components/UserPicker'
import adminStyles from '../../styles/admin.module.css'
import styles from '../../styles/share.module.css'
import { Fields, Submit } from '../admin/Panel'
import { Told } from './Told'

type Kind = 'run' | 'strategy'

const KINDS: readonly (readonly [Kind, string])[] = [
  ['run', 'A run'],
  ['strategy', 'A strategy'],
]

function versions(latest: number) {
  return Array.from({ length: latest }, (_, at) => String(latest - at)).map((version) => [version, `version ${version}`] as const)
}

function useChoices() {
  const runs = useRunList()
  const strategies = useStrategies()
  const runRows = runs.data ?? []
  const strategyRows = strategies.data?.items ?? []
  return {
    runs: runRows,
    strategies: strategyRows,
    runOptions: [
      ['', runs.isPending ? 'Reading your runs…' : 'Choose a run', true] as const,
      ...runRows.map((run) => [run.id, run.name] as const),
    ],
    strategyOptions: [
      ['', strategies.isPending ? 'Reading your strategies…' : 'Choose a strategy', true] as const,
      ...strategyRows.map((strategy) => [strategy.id, strategy.name] as const),
    ],
  }
}

export function ShareForm() {
  const [kind, setKind] = useState<Kind>('run')
  const [run, setRun] = useState('')
  const [strategy, setStrategy] = useState('')
  const [version, setVersion] = useState('')
  const [chosen, setChosen] = useState<readonly string[]>([])
  const choices = useChoices()
  const send = useSendToEach([givenKey, ['runs']])
  const named = choices.runs.find((row) => row.id === run)
  const picked = choices.strategies.find((row) => row.id === strategy)
  const shownVersion = version || String(picked?.latest_version ?? '')
  const ready = chosen.length > 0 && !send.isPending && (kind === 'run' ? named !== undefined : picked !== undefined)

  function choose(next: Kind) {
    setKind(next)
    send.reset()
  }

  function sending(): ToEach | null {
    if (kind === 'run' && named) {
      return {
        path: `/api/v1/runs/${named.id}/shares`,
        usernames: chosen,
        body: (username) => ({ grantee_username: username }),
        done: (username) => `Shared ${named.name} with ${username}`,
      }
    }
    if (kind === 'strategy' && picked) {
      const copied = Number(shownVersion)
      return {
        path: `/api/v1/strategies/${picked.id}/copy`,
        usernames: chosen,
        body: (username) => ({ grantee_username: username, version: copied }),
        done: (username) => `${username} has a copy of ${picked.name}, version ${copied}`,
      }
    }
    return null
  }

  function submit(event: FormEvent) {
    event.preventDefault()
    const each = sending()
    if (each) {
      send.mutate(each, { onSuccess: (outcomes) => setChosen(stillChosen(outcomes)) })
    }
  }

  return (
    <form className={adminStyles.form} aria-label="Share or give" onSubmit={submit}>
      <h2>Share or give</h2>
      <fieldset className={styles.kinds}>
        <legend className={adminStyles.note}>What to share</legend>
        {KINDS.map(([value, label]) => (
          <label key={value}>
            <input type="radio" name="kind" checked={kind === value} onChange={() => choose(value)} />
            {label}
          </label>
        ))}
      </fieldset>
      <Fields>
        {kind === 'run' ? (
          <Choose label="Run" value={run} options={choices.runOptions} onChange={setRun} />
        ) : (
          <>
            <Choose
              label="Strategy"
              value={strategy}
              options={choices.strategyOptions}
              onChange={(next) => {
                setStrategy(next)
                setVersion('')
              }}
            />
            {picked && (
              <Choose label="Version" value={shownVersion} options={versions(picked.latest_version)} onChange={setVersion} />
            )}
          </>
        )}
      </Fields>
      <UserPicker label="Share with" chosen={chosen} onChange={setChosen} />
      <p className={adminStyles.note}>
        {kind === 'run'
          ? 'Each reads the run and cannot change it.'
          : 'Each gets a strategy of their own, which names you.'}{' '}
        Each is told in the app.
      </p>
      <Submit>
        <button type="submit" data-variant="primary" disabled={!ready}>
          {kind === 'run' ? 'Share read-only' : 'Give a copy'}
        </button>
      </Submit>
      <Told outcomes={send.data} />
    </form>
  )
}
