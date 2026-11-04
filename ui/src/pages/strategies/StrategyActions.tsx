import { useNavigate } from '@tanstack/react-router'
import { useState } from 'react'
import { useChangeStrategy, useDeleteStrategy, useGiveCopy } from '../../api/queries/strategies'
import type { StrategyFull } from '../../api/types/strategies'
import { Refusal } from '../../builder/DocumentParts'
import { Choose, Text } from '../../builder/fields'
import styles from '../../styles/builder.module.css'
import { Confirm } from './Confirm'

export function GiveCopy({ detail, version }: { detail: StrategyFull; version: number }) {
  const give = useGiveCopy(detail.id)
  const [username, setUsername] = useState('')
  const [chosen, setChosen] = useState(String(version))
  const options = detail.versions.map(({ version: each }) => [String(each), `version ${each}`] as const)
  return (
    <fieldset className={styles.section}>
      <legend>Give a copy</legend>
      <div className={styles.row}>
        <Text label="Username" value={username} onChange={setUsername} />
        <Choose label="Version" value={chosen} options={options} onChange={setChosen} />
        <button
          type="button"
          disabled={username.trim() === '' || give.isPending}
          onClick={() => give.mutate({ grantee_username: username.trim(), version: Number(chosen) })}
        >
          Give a copy
        </button>
      </div>
      <p className={styles.note}>They get a strategy of their own, and it names you.</p>
      {give.isSuccess && <p role="status">{`${give.variables.grantee_username} has a copy of version ${give.variables.version}.`}</p>}
      <Refusal error={give.error} />
    </fieldset>
  )
}

export function KeepOrDelete({ detail }: { detail: StrategyFull }) {
  const change = useChangeStrategy(detail.id)
  const remove = useDeleteStrategy(detail.id)
  const navigate = useNavigate()
  return (
    <>
      <div className={styles.actions}>
        <button type="button" disabled={change.isPending} onClick={() => change.mutate({ archived: !detail.archived })}>
          {detail.archived ? 'Bring back' : 'Archive'}
        </button>
        <Confirm
          action="Delete"
          question={`Delete ${detail.name} for good?`}
          yes="Yes, delete"
          onYes={() => remove.mutate(undefined, { onSuccess: () => navigate({ to: '/strategies' }) })}
        />
      </div>
      <Refusal error={change.error ?? remove.error} />
    </>
  )
}
