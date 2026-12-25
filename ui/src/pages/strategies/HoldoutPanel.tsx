import { Link } from '@tanstack/react-router'
import { useVersion } from '../../api/queries/runs'
import { type Range, useHoldout, useLockHoldout, useUnderlyings } from '../../api/queries/strategies'
import type { Holdout, StrategyFull } from '../../api/types/strategies'
import { Refusal } from '../../builder/DocumentParts'
import { Text } from '../../builder/fields'
import styles from '../../styles/builder.module.css'
import layout from '../../styles/setup.module.css'
import { dataOffer } from '../runs/dataChoice'
import { backing } from '../runs/setup'
import { useRangeDays } from '../runs/useRangeDays'
import { YearChoices } from '../runs/YearChoices'
import { Confirm } from './Confirm'
import { SpendHoldout } from './SpendHoldout'
import { ReadAgain } from '../../components/ReadAgain'
import { useKept } from '../shell/kept'

function overlaps(spent: Holdout, from: string, to: string) {
  return from !== '' && to !== '' && from <= spent.to_date && to >= spent.from_date
}

function LockYears({ id, version, range, onYear }: { id: string; version: number; range: Range; onYear: (range: Range) => void }) {
  const legs = useVersion(id, version)
  const everything = useUnderlyings()
  const spec = legs.data?.spec
  const whole = backing(everything.data, spec)
  const offer = dataOffer(everything.data, spec, whole)
  const sides = { seconds: offer.seconds === null, minutes: offer.minutes === null }
  const days = useRangeDays({ spec, whole, sides, timeframe: '' })
  const waiting = legs.isPending || everything.isPending || days.waiting
  return <YearChoices days={{ ...days, waiting }} range={range} onYear={onYear} />
}

function Lock({ id, version, spent }: { id: string; version: number; spent: Holdout | null }) {
  const lock = useLockHoldout(id)
  const [from, setFrom] = useKept(`strategy:${id}:holdout:from`, '')
  const [to, setTo] = useKept(`strategy:${id}:holdout:to`, '')
  const already = spent && overlaps(spent, from, to) ? spent : null
  return (
    <>
      <p className={styles.note}>
        Keep the most recent dates of the archive for one last run: nothing of this strategy, or of any strategy of yours in its family of copies, may touch them until the hold-out is spent.
      </p>
      <LockYears
        id={id}
        version={version}
        range={{ from, to }}
        onYear={(range) => {
          setFrom(range.from)
          setTo(range.to)
        }}
      />
      <div className={layout.fields}>
        <Text label="Hold-out from" type="date" value={from} onChange={setFrom} />
        <Text label="Hold-out to" type="date" value={to} onChange={setTo} />
      </div>
      {already && (
        <p className={styles.problem}>
          {`These dates overlap the hold-out spent over ${already.from_date} to ${already.to_date}. A hold-out is spent once, so its dates cannot be locked again: choose dates outside it.`}
        </p>
      )}
      <Confirm
        action="Lock a hold-out"
        question={`No run, sweep or analysis of this strategy, or of any strategy of yours in its family of copies, may touch ${from} to ${to} until the hold-out is spent, once. It cannot be unlocked.`}
        yes="Yes, lock it"
        disabled={from === '' || to === '' || already !== null || lock.isPending}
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

function Locked({
  detail,
  holdout,
  version,
  canChange,
}: {
  detail: StrategyFull
  holdout: Holdout
  version: number
  canChange: boolean
}) {
  return (
    <>
      <p>{`Locked: ${holdout.from_date} to ${holdout.to_date}. No run, sweep or analysis of this strategy, or of any strategy of yours in its family of copies, may touch them.`}</p>
      {canChange && <SpendHoldout detail={detail} holdout={holdout} version={version} />}
    </>
  )
}

function Body({ detail, version, canChange }: { detail: StrategyFull; version: number; canChange: boolean }) {
  const holdout = useHoldout(detail.id)
  if (holdout.isPending) {
    return <p className={styles.note}>Reading the hold-out…</p>
  }
  if (holdout.data === undefined) {
    return <Refusal error={holdout.error} />
  }
  return (
    <>
      <ReadAgain what="The hold-out" query={holdout} />
      <HoldoutState detail={detail} holdout={holdout.data} version={version} canChange={canChange} />
    </>
  )
}

function HoldoutState({
  detail,
  holdout,
  version,
  canChange,
}: {
  detail: StrategyFull
  holdout: Holdout | null
  version: number
  canChange: boolean
}) {
  if (holdout === null) {
    return canChange ? <Lock id={detail.id} version={version} spent={null} /> : <p className={styles.note}>No hold-out is locked.</p>
  }
  if (holdout.spent_ts === null) {
    return <Locked detail={detail} holdout={holdout} version={version} canChange={canChange} />
  }
  return (
    <>
      <Spent holdout={holdout} />
      {canChange && <Lock id={detail.id} version={version} spent={holdout} />}
    </>
  )
}

export function HoldoutPanel({
  detail,
  version,
  canChange,
}: {
  detail: StrategyFull
  version: number
  canChange: boolean
}) {
  return (
    <fieldset className={layout.panel}>
      <legend className={layout.panelHead}>Hold-out</legend>
      <Body detail={detail} version={version} canChange={canChange} />
    </fieldset>
  )
}
