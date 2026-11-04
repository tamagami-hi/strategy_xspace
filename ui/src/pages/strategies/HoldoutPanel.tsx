import { Link } from '@tanstack/react-router'
import { useState } from 'react'
import { useHoldout, useLockHoldout } from '../../api/queries/strategies'
import type { Holdout, StrategyFull } from '../../api/types/strategies'
import { Refusal } from '../../builder/DocumentParts'
import { Text } from '../../builder/fields'
import styles from '../../styles/builder.module.css'
import { Confirm } from './Confirm'
import { SpendHoldout } from './SpendHoldout'

function Lock({ id }: { id: string }) {
  const lock = useLockHoldout(id)
  const [from, setFrom] = useState('')
  const [to, setTo] = useState('')
  return (
    <>
      <p className={styles.note}>
        Keep the most recent dates of the archive for one last run: nothing of this strategy may touch them until the hold-out is spent.
      </p>
      <div className={styles.row}>
        <Text label="Hold-out from" type="date" value={from} onChange={setFrom} />
        <Text label="Hold-out to" type="date" value={to} onChange={setTo} />
      </div>
      <Confirm
        action="Lock a hold-out"
        question={`No run, sweep or analysis of this strategy may touch ${from} to ${to} until the hold-out is spent, once. It cannot be unlocked.`}
        yes="Yes, lock it"
        disabled={from === '' || to === '' || lock.isPending}
        onYes={() => lock.mutate({ from_date: from, to_date: to })}
      />
      <Refusal error={lock.error} />
    </>
  )
}

function Spent({ holdout }: { holdout: Holdout }) {
  return (
    <>
      <p>{`Spent: ${holdout.from_date} to ${holdout.to_date}, once.`}</p>
      {holdout.spent_run_id && (
        <Link to="/runs/$id" params={{ id: holdout.spent_run_id }}>
          The run it went on
        </Link>
      )}
    </>
  )
}

function Locked({ detail, holdout, version }: { detail: StrategyFull; holdout: Holdout; version: number }) {
  return (
    <>
      <p>{`Locked: ${holdout.from_date} to ${holdout.to_date}. No run, sweep or analysis of this strategy may touch them.`}</p>
      <SpendHoldout detail={detail} holdout={holdout} version={version} />
    </>
  )
}

function Body({ detail, version }: { detail: StrategyFull; version: number }) {
  const holdout = useHoldout(detail.id)
  if (holdout.isPending) {
    return <p className={styles.note}>Reading the hold-out…</p>
  }
  if (holdout.isError) {
    return <Refusal error={holdout.error} />
  }
  if (holdout.data === null) {
    return <Lock id={detail.id} />
  }
  return holdout.data.spent_ts === null ? (
    <Locked detail={detail} holdout={holdout.data} version={version} />
  ) : (
    <Spent holdout={holdout.data} />
  )
}

export function HoldoutPanel({ detail, version }: { detail: StrategyFull; version: number }) {
  return (
    <fieldset className={styles.section}>
      <legend>Hold-out</legend>
      <Body detail={detail} version={version} />
    </fieldset>
  )
}
